//! A picture shrunk to the size that its box shows, from the pixels as they were decoded and a row of the result at a time.
//!
//! The picture of a Retina screenshot is 20 MB of pixels. It used to be shrunk on a copy of its own (`to_vec`, 20 MB more) that had its colours multiplied by its alpha in place, and `imageops::resize` made a
//! table of floating point numbers as wide as the picture and as high as the result before it made the result (33 MB at the size of a Thread's picture). Here the same numbers are made by the same sums in the
//! same order, and so are the same bytes, from the decoded pixels where they lie: the colours are multiplied by their alpha as each row is first needed (a few rows are held at a time), the rows are
//! summed into one row of floating point numbers, and that row is shrunk across into a row of the result. What is held beyond the decoded pixels and the result is a few rows of the picture.

use std::collections::VecDeque;

/// How the bytes that are handed over are laid out, a pixel after a pixel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Layout {
    /// Red, green, blue, alpha: what the decoders of the `image` library make.
    Rgba,
    /// Red, green, blue: a picture that has no alpha, which is seen all over.
    Rgb,
    /// Blue, green, red, alpha: what GPUI keeps a decoded picture in, and what the result is made in.
    Bgra,
}

impl Layout {
    /// How many bytes a pixel takes.
    const fn step(self) -> usize {
        match self {
            Layout::Rgb => 3,
            Layout::Rgba | Layout::Bgra => 4,
        }
    }

    /// The pixel as blue, green, red and alpha, as it is before a mean is taken of it.
    #[inline]
    fn straight(self, pixel: &[u8]) -> [u8; 4] {
        match self {
            Layout::Bgra => [pixel[0], pixel[1], pixel[2], pixel[3]],
            Layout::Rgba => [pixel[2], pixel[1], pixel[0], pixel[3]],
            Layout::Rgb => [pixel[2], pixel[1], pixel[0], 255],
        }
    }

    /// The pixel as blue, green, red and alpha with each colour multiplied by the alpha as much as it can be seen: a see-through texel is black in most files, and a mean that took its colour in would run a dark
    /// line along every edge of a picture that is cut out of its background.
    #[inline]
    fn premultiplied(self, pixel: &[u8]) -> [u8; 4] {
        let [blue, green, red, alpha] = self.straight(pixel);
        if alpha == 255 {
            return [blue, green, red, alpha];
        }
        let seen = u32::from(alpha);
        let by = |colour: u8| ((u32::from(colour) * seen + 127) / 255) as u8;
        [by(blue), by(green), by(red), alpha]
    }
}

/// One row of a picture, `from`, as blue, green, red and alpha with each colour multiplied by its alpha (`Layout::premultiplied`), into `into`, four bytes a pixel. A picture is nearly all seen whole, and a colour that
/// is multiplied by an alpha of 255 is the colour it was, so sixteen pixels that all are seen whole are only turned about, a word at a time (the sum for each pixel took as long as the rest of the shrink); the pixels
/// that are not are done one by one.
fn premultiply_row(layout: Layout, from: &[u8], into: &mut [u8]) {
    const AT_ONCE: usize = 16;
    for (from, into) in from.chunks(AT_ONCE * layout.step()).zip(into.chunks_mut(AT_ONCE * 4)) {
        match layout {
            Layout::Rgb => {
                for (pixel, texel) in from.chunks_exact(3).zip(into.chunks_exact_mut(4)) {
                    texel.copy_from_slice(&[pixel[2], pixel[1], pixel[0], 255]);
                }
            }
            Layout::Rgba | Layout::Bgra => {
                let words = || from.chunks_exact(4).map(|pixel| u32::from_le_bytes([pixel[0], pixel[1], pixel[2], pixel[3]]));
                if words().fold(u32::MAX, |all, word| all & word) >> 24 == 255 {
                    for (word, texel) in words().zip(into.chunks_exact_mut(4)) {
                        let turned = if layout == Layout::Rgba { (word & 0xFF00_FF00) | ((word & 0xFF) << 16) | ((word >> 16) & 0xFF) } else { word };
                        texel.copy_from_slice(&turned.to_le_bytes());
                    }
                } else {
                    for (pixel, texel) in from.chunks_exact(4).zip(into.chunks_exact_mut(4)) {
                        texel.copy_from_slice(&layout.premultiplied(pixel));
                    }
                }
            }
        }
    }
}

/// The texels of one side of the picture that one texel of the result takes its mean from, and how much of each: the weights of a triangle as wide as the step from one new texel to the next (or one old texel
/// where the picture is made larger), which are the weights that `imageops::resize` takes for `FilterType::Triangle`, found by the same sums.
struct Span {
    /// The first texel that counts.
    left: usize,
    /// How much each of the texels from `left` on counts: they add up to one.
    weights: Vec<f32>,
}

/// The spans of every texel of a side that is `want` long made from one that is `have` long.
fn spans(have: u32, want: u32) -> Vec<Span> {
    let triangle = |x: f32| if x.abs() < 1.0 { 1.0 - x.abs() } else { 0.0 };
    let ratio = have as f32 / want as f32;
    let spread = if ratio < 1.0 { 1.0 } else { ratio };
    let support = 1.0 * spread;
    (0..want)
        .map(|out| {
            // The point of the old side at the middle of the texel of the new one, and the bounds of the old texels that the mean takes in.
            let middle = (out as f32 + 0.5) * ratio;
            let left = ((middle - support).floor() as i64).clamp(0, i64::from(have) - 1);
            let right = ((middle + support).ceil() as i64).clamp(left + 1, i64::from(have));
            // The kernel treats the middle of a texel as nought.
            let middle = middle - 0.5;
            let mut sum = 0.0;
            let mut weights: Vec<f32> = (left..right)
                .map(|texel| {
                    let weight = triangle((texel as f32 - middle) / spread);
                    sum += weight;
                    weight
                })
                .collect();
            for weight in &mut weights {
                *weight /= sum;
            }
            Span { left: left as usize, weights }
        })
        .collect()
}

/// The nearest byte to what a sum came to.
#[inline]
fn nearest(sum: f32) -> u8 {
    sum.clamp(0.0, 255.0).round() as u8
}

/// The pixels of a picture of `size` (`pixels` laid out as `layout` says) shrunk to `to`, as blue, green, red and alpha, four bytes each: each new texel is the mean of the old ones that fall in it, each as
/// much as it can be seen, and the colour that comes of it is the colour of what can be seen (a texel that is see-through all over is nothing). The very bytes that `super::shrunk` makes of the same pixels
/// where they are blue, green, red, alpha (`lean_tests` says so), made with room for the result and a few rows beside it where `super::shrunk` needs a copy of the picture and a table of numbers of its
/// width and the height of the result. A picture that is that size already is the pixels as they are. None where `pixels` are not as many as `size` says or a side is nought.
pub(crate) fn shrunk_from(pixels: &[u8], layout: Layout, size: (u32, u32), to: (u32, u32)) -> Option<Vec<u8>> {
    shrunk_across(pixels, layout, size, to, 1)
}

/// `shrunk_from`, where up to `stripes` threads each make a run of the rows of the result: the thread that is here makes the first run and waits for the others. A row of the result is made of the rows of the
/// picture that it takes in and of nothing that another row made, by the same sums in the same order, so whoever makes it and however many make the picture together, the bytes are the same (`lean_tests` says
/// so). Each thread holds a few rows of the picture of its own, as `shrunk_from` does, and none holds a copy of it.
pub(crate) fn shrunk_across(pixels: &[u8], layout: Layout, size: (u32, u32), to: (u32, u32), stripes: usize) -> Option<Vec<u8>> {
    let (width, height) = (usize::try_from(size.0).ok()?, usize::try_from(size.1).ok()?);
    let (to_width, to_height) = (usize::try_from(to.0).ok()?, usize::try_from(to.1).ok()?);
    if width == 0 || height == 0 || to_width == 0 || to_height == 0 || pixels.len() != width.checked_mul(height)?.checked_mul(layout.step())? {
        return None;
    }
    let mut out = vec![0u8; to_width.checked_mul(to_height)?.checked_mul(4)?];
    let step = layout.step();
    if size == to {
        for (pixel, texel) in pixels.chunks_exact(step).zip(out.chunks_exact_mut(4)) {
            texel.copy_from_slice(&layout.straight(pixel));
        }
        return Some(out);
    }
    let (rows, columns) = (spans(size.1, to.1), spans(size.0, to.0));
    let stripes = stripes.clamp(1, to_height);
    if stripes == 1 {
        make_rows(pixels, layout, width, &rows, &columns, &mut out);
        return Some(out);
    }
    let (per, wide) = (to_height.div_ceil(stripes), to_width * 4);
    let mut all_started = true;
    std::thread::scope(|scope| {
        let mut runs = out.chunks_mut(per * wide).enumerate();
        let own = runs.next();
        for (at, run) in runs {
            let (rows, columns) = (&rows[at * per..at * per + run.len() / wide], &columns);
            let started = std::thread::Builder::new().name("picture-shrink".into()).spawn_scoped(scope, move || make_rows(pixels, layout, width, rows, columns, run));
            all_started &= started.is_ok();
        }
        if let Some((_, run)) = own {
            make_rows(pixels, layout, width, &rows[..run.len() / wide], &columns, run);
        }
    });
    if !all_started {
        // A thread that could not be started left its rows unmade: they are all made here, over again, in the very bytes.
        make_rows(pixels, layout, width, &rows, &columns, &mut out);
    }
    Some(out)
}

/// The rows of the result that `rows` say, made into `out`, which is as many rows as they are, each as many texels as `columns` say, four bytes a texel. Only the rows of the picture that the next row of the
/// result takes in are held, and these are the rows that `rows` need: a run of rows made alone is the same bytes as that run made in the middle of the whole.
fn make_rows(pixels: &[u8], layout: Layout, width: usize, rows: &[Span], columns: &[Span], out: &mut [u8]) {
    let line = width * layout.step();
    let to_width = columns.len();
    // The rows that the next texel of the result takes in, multiplied by their alpha, the nearest first; and the rows that are done with, to be written over.
    let mut near: VecDeque<(usize, Vec<u8>)> = VecDeque::new();
    let mut spare: Vec<Vec<u8>> = Vec::new();
    // The sums of the rows that make one row of the result, across the whole width.
    let mut across = vec![0f32; width * 4];
    for (down, row) in rows.iter().enumerate() {
        while near.front().is_some_and(|(at, _)| *at < row.left) {
            if let Some((_, done)) = near.pop_front() {
                spare.push(done);
            }
        }
        let mut next = near.back().map_or(row.left, |(at, _)| at + 1).max(row.left);
        while next < row.left + row.weights.len() {
            let mut held = spare.pop().unwrap_or_else(|| vec![0u8; width * 4]);
            premultiply_row(layout, &pixels[next * line..(next + 1) * line], &mut held);
            near.push_back((next, held));
            next += 1;
        }
        across.fill(0.0);
        let first = near.front().map_or(0, |(at, _)| *at);
        for (n, weight) in row.weights.iter().enumerate() {
            let (_, held) = &near[row.left + n - first];
            for (sum, byte) in across.iter_mut().zip(held.iter()) {
                *sum += f32::from(*byte) * weight;
            }
        }
        for (right, column) in columns.iter().enumerate() {
            let mut sums = [0f32; 4];
            let cells = &across[column.left * 4..(column.left + column.weights.len()) * 4];
            for (cell, weight) in cells.chunks_exact(4).zip(&column.weights) {
                sums[0] += cell[0] * weight;
                sums[1] += cell[1] * weight;
                sums[2] += cell[2] * weight;
                sums[3] += cell[3] * weight;
            }
            let [mut blue, mut green, mut red, alpha] = sums.map(nearest);
            if alpha == 0 {
                blue = 0;
                green = 0;
                red = 0;
            } else if alpha != 255 {
                // The colours come back from what they were multiplied by; a texel that is seen whole was not changed by it, and does not need the three divisions.
                let seen = u32::from(alpha);
                let back = |colour: u8| ((u32::from(colour) * 255 + seen / 2) / seen).min(255) as u8;
                blue = back(blue);
                green = back(green);
                red = back(red);
            }
            let at = (down * to_width + right) * 4;
            out[at..at + 4].copy_from_slice(&[blue, green, red, alpha]);
        }
    }
}
