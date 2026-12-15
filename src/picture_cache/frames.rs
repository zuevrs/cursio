//! How many frames a picture that moves has, counted by stepping over the blocks of its file with not one pixel decoded. GPUI decodes every frame of a GIF or of an animated WebP to a picture of the whole screen, so what such a
//! picture takes is its screen as many times as it has frames, and a header cannot say that: a GIF of a hundred bytes a frame that has a screen of 8,192 by 8,192 and four frames holds 1.3 GB at once.

use std::io::{Read, Seek};

/// The pixels that all the frames of the picture in `source` take together (its `screen` once for each frame) where it has more than one, and none where it has one or is neither a GIF nor a WebP. Counting stops when the
/// frames are more than `most` pixels, so the work is bounded by the size that is refused and not by the size of the file.
pub(super) fn moving_pixels<R: Read + Seek>(source: &mut R, screen: u64, most: u64) -> u64 {
    let mut magic = [0_u8; 12];
    if source.rewind().is_err() || source.read_exact(&mut magic).is_err() || source.rewind().is_err() {
        return 0;
    }
    // Never fewer than two: a screen that is over the bound by itself is over it with a second frame, and a picture of one frame is no picture that moves.
    let most_frames = (most / screen.max(1) + 1).max(2);
    let mut frames = 0;
    if magic.starts_with(b"GIF8") {
        let _ = gif(source, most_frames, &mut frames);
    } else if magic.starts_with(b"RIFF") && magic[8..].starts_with(b"WEBP") {
        let _ = webp(source, most_frames, &mut frames);
    }
    if frames > 1 { screen.saturating_mul(frames) } else { 0 }
}

fn byte(source: &mut impl Read) -> Option<u8> {
    let mut one = [0_u8; 1];
    source.read_exact(&mut one).ok()?;
    Some(one[0])
}

/// Reads and drops `count` bytes: what is stepped over is read once and never held.
fn pass(source: &mut impl Read, mut count: u64) -> Option<()> {
    let mut hole = [0_u8; 256];
    while count > 0 {
        let step = count.min(hole.len() as u64) as usize;
        source.read_exact(&mut hole[..step]).ok()?;
        count -= step as u64;
    }
    Some(())
}

/// The sub-blocks of a GIF, up to the one of no bytes that ends them.
fn blocks(source: &mut impl Read) -> Option<()> {
    loop {
        match byte(source)? {
            0 => return Some(()),
            size => pass(source, u64::from(size))?,
        }
    }
}

/// The frames of a GIF up to `most`, counted into `frames` as they are met (a file that breaks off is the frames that came before).
fn gif(source: &mut impl Read, most: u64, frames: &mut u64) -> Option<()> {
    // The signature, then the screen: its size, the flags (the first bit says a table of colours follows, the last three how long it is), the background and the shape of a pixel.
    pass(source, 6)?;
    let mut screen = [0_u8; 7];
    source.read_exact(&mut screen).ok()?;
    if screen[4] & 0x80 != 0 {
        pass(source, 3 << ((screen[4] & 7) + 1))?;
    }
    loop {
        match byte(source)? {
            // An extension: its label, then its blocks.
            0x21 => {
                byte(source)?;
                blocks(source)?;
            }
            // A frame: where it is and how big (9 bytes), its own table of colours where it has one, the least size of a code, its blocks.
            0x2c => {
                let mut place = [0_u8; 9];
                source.read_exact(&mut place).ok()?;
                if place[8] & 0x80 != 0 {
                    pass(source, 3 << ((place[8] & 7) + 1))?;
                }
                byte(source)?;
                blocks(source)?;
                *frames += 1;
                if *frames >= most {
                    return Some(());
                }
            }
            // The end of the file, or what is no block.
            _ => return Some(()),
        }
    }
}

/// The frames of an animated WebP up to `most`, counted into `frames`: the chunks of the file that are `ANMF`, each of which holds a frame (what the decoder counts too).
fn webp(source: &mut impl Read, most: u64, frames: &mut u64) -> Option<()> {
    let mut riff = [0_u8; 12];
    source.read_exact(&mut riff).ok()?;
    // The file ends where the RIFF says: what is after it is no chunk.
    let mut left = u64::from(u32::from_le_bytes([riff[4], riff[5], riff[6], riff[7]])).saturating_sub(4);
    while left >= 8 {
        let mut head = [0_u8; 8];
        source.read_exact(&mut head).ok()?;
        let size = u64::from(u32::from_le_bytes([head[4], head[5], head[6], head[7]]));
        if head.starts_with(b"ANMF") {
            *frames += 1;
            if *frames >= most {
                return Some(());
            }
        }
        // A chunk has its payload padded to an even size.
        let whole = size + (size & 1);
        pass(source, whole)?;
        left = left.saturating_sub(8 + whole);
    }
    Some(())
}
