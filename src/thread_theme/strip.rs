//! A picture made fit to be shared. A file that came out of a drawing program holds more than its pixels: the program and the person that made it, the folder it
//! was saved in, a place on a map, a smaller copy of what it looked like before it was cropped. None of that is the look of a scene, so none of it is passed on.
//!
//! `clean` walks the file by its own structure (the chunks of a PNG, the segments of a JPEG, the chunks of a WebP), keeps what a decoder needs to draw the pixels,
//! leaves out the rest and whatever lies after the picture's end (a second file hidden behind the first is the oldest way of carrying something past a check), and
//! refuses a file that is cut short, whose checksums are wrong or whose parts do not make a picture. What leaves Cursio is whole, and so is what comes in: the
//! pixels are never decoded or drawn again, so not one of them changes.

use crate::plugin_scenes::{PictureFormat, sniff};

/// A picture after `clean`.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Clean {
    /// The same picture without what was not the pixels'.
    pub bytes: Vec<u8>,
    pub format: PictureFormat,
    /// How many bytes were left out, of the parts that say who and where, and of what lay after the end.
    pub left_out: usize,
}

/// What is wrong with a picture, in words that follow "picture `NAME` ".
pub(super) type Damage = &'static str;

/// The picture, whole and without what is personal in it; or what is wrong with it.
pub(super) fn clean(bytes: &[u8]) -> Result<Clean, Damage> {
    let format = sniff(bytes).ok_or("is not a PNG, JPEG or WebP picture (the start of the file says it is something else)")?;
    let bytes_out = match format {
        PictureFormat::Png => png(bytes)?,
        PictureFormat::Jpeg => jpeg(bytes)?,
        PictureFormat::Webp => webp(bytes)?,
    };
    let left_out = bytes.len().saturating_sub(bytes_out.len());
    Ok(Clean { bytes: bytes_out, format, left_out })
}

// ---- PNG ---------------------------------------------------------------------------------------------------

const PNG_START: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

/// The chunks of a PNG that a decoder draws with. The others hold words (`tEXt`, `zTXt`, `iTXt`), the time (`tIME`), the camera's own data (`eXIf`) or something that a program of
/// one maker keeps for itself, and are left out.
const PNG_KEPT: &[&[u8; 4]] = &[
    b"IHDR", b"PLTE", b"IDAT", b"IEND", b"tRNS", b"gAMA", b"cHRM", b"sRGB", b"iCCP", b"sBIT", b"cICP", b"bKGD", b"hIST", b"pHYs", b"acTL", b"fcTL", b"fdAT",
];

fn png(bytes: &[u8]) -> Result<Vec<u8>, Damage> {
    let mut out = Vec::with_capacity(bytes.len());
    out.extend_from_slice(PNG_START);
    let mut at = PNG_START.len();
    let (mut first, mut data, mut ended) = (true, false, false);
    while at < bytes.len() && !ended {
        let head = bytes.get(at..at + 8).ok_or("is cut short")?;
        let length = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
        let kind: [u8; 4] = [head[4], head[5], head[6], head[7]];
        let end = at.checked_add(12).and_then(|start| start.checked_add(length)).ok_or("is cut short")?;
        if end > bytes.len() {
            return Err("is cut short");
        }
        if !kind.iter().all(u8::is_ascii_alphabetic) {
            return Err("has a part whose name is not letters");
        }
        let body = &bytes[at + 8..at + 8 + length];
        let sum = u32::from_be_bytes([bytes[end - 4], bytes[end - 3], bytes[end - 2], bytes[end - 1]]);
        if crc32(&kind, body) != sum {
            return Err("has a part whose checksum is wrong");
        }
        if first && (&kind != b"IHDR" || length != 13) {
            return Err("does not begin with its header");
        }
        if !first && &kind == b"IHDR" {
            return Err("has its header twice");
        }
        first = false;
        data |= &kind == b"IDAT";
        ended = &kind == b"IEND";
        if PNG_KEPT.iter().any(|kept| **kept == kind) {
            out.extend_from_slice(&bytes[at..end]);
        }
        at = end;
    }
    if first || !data || !ended {
        return Err("is cut short");
    }
    Ok(out)
}

/// The checksum of a PNG part: its name and its bytes.
fn crc32(kind: &[u8; 4], body: &[u8]) -> u32 {
    const TABLE: [u32; 256] = {
        let mut table = [0u32; 256];
        let mut at = 0;
        while at < 256 {
            let mut crc = at as u32;
            let mut bit = 0;
            while bit < 8 {
                crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
                bit += 1;
            }
            table[at] = crc;
            at += 1;
        }
        table
    };
    let mut crc = u32::MAX;
    for byte in kind.iter().chain(body) {
        crc = TABLE[((crc ^ u32::from(*byte)) & 0xFF) as usize] ^ (crc >> 8);
    }
    !crc
}

// ---- JPEG --------------------------------------------------------------------------------------------------

/// Whether a JPEG segment is kept: the tables, the frame and the scan always; of the application segments only the three that colours depend on (`JFIF`, the colour profile, and
/// `Adobe`'s word for how the channels are read). A comment and any other application segment (the camera's `Exif`, `XMP`, the editor's own) are left out.
fn jpeg_kept(marker: u8, body: &[u8]) -> bool {
    match marker {
        0xE0 => body.starts_with(b"JFIF\0"),
        0xE2 => body.starts_with(b"ICC_PROFILE\0"),
        0xEE => body.starts_with(b"Adobe"),
        0xE1 | 0xE3..=0xED | 0xEF | 0xFE => false,
        _ => true,
    }
}

fn jpeg(bytes: &[u8]) -> Result<Vec<u8>, Damage> {
    let mut out = Vec::with_capacity(bytes.len());
    out.extend_from_slice(&[0xFF, 0xD8]);
    let mut at = 2;
    let (mut framed, mut scanned) = (false, false);
    loop {
        if *bytes.get(at).ok_or("is cut short")? != 0xFF {
            return Err("has bytes where a segment should begin");
        }
        while bytes.get(at) == Some(&0xFF) {
            at += 1;
        }
        let marker = *bytes.get(at).ok_or("is cut short")?;
        at += 1;
        match marker {
            0x00 | 0xD8 => return Err("has a segment that no picture has"),
            0xD9 => {
                if !framed || !scanned {
                    return Err("holds no picture (no frame or no scan before its end)");
                }
                out.extend_from_slice(&[0xFF, 0xD9]);
                return Ok(out);
            }
            0x01 | 0xD0..=0xD7 => out.extend_from_slice(&[0xFF, marker]),
            _ => {
                let head = bytes.get(at..at + 2).ok_or("is cut short")?;
                let length = usize::from(u16::from_be_bytes([head[0], head[1]]));
                if length < 2 {
                    return Err("has a segment that is shorter than its own length");
                }
                let end = at + length;
                let body = bytes.get(at + 2..end).ok_or("is cut short")?;
                framed |= matches!(marker, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF);
                if jpeg_kept(marker, body) {
                    out.extend_from_slice(&[0xFF, marker]);
                    out.extend_from_slice(&bytes[at..end]);
                }
                at = end;
                if marker == 0xDA {
                    if !framed {
                        return Err("has a scan before its frame");
                    }
                    scanned = true;
                    // The scan's bytes run to the next segment: a 0xFF in them is followed by 0x00 (the byte itself) or by a restart marker, and by nothing else.
                    let begins = at;
                    loop {
                        let here = bytes[at..].iter().position(|byte| *byte == 0xFF).ok_or("is cut short")? + at;
                        match bytes.get(here + 1) {
                            None => return Err("is cut short"),
                            Some(0x00 | 0xD0..=0xD7) => at = here + 2,
                            Some(_) => {
                                at = here;
                                break;
                            }
                        }
                    }
                    out.extend_from_slice(&bytes[begins..at]);
                }
            }
        }
    }
}

// ---- WebP --------------------------------------------------------------------------------------------------

/// The chunks of a WebP that a decoder draws with: the picture's own (`VP8 `, `VP8L`), the frame's header and the alpha, the animation's and the colour profile. `EXIF` and `XMP ` are
/// what the maker's program left, and the rest is not the format's.
const WEBP_KEPT: &[&[u8; 4]] = &[b"VP8 ", b"VP8L", b"VP8X", b"ALPH", b"ANIM", b"ANMF", b"ICCP"];

fn webp(bytes: &[u8]) -> Result<Vec<u8>, Damage> {
    let size = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    let end = size.checked_add(8).ok_or("is cut short")?;
    if size < 4 || end > bytes.len() {
        return Err("is cut short");
    }
    let mut body = Vec::with_capacity(end);
    let mut at = 12;
    let mut picture = false;
    while at < end {
        let head = bytes.get(at..at + 8).filter(|_| at + 8 <= end).ok_or("is cut short")?;
        let kind: [u8; 4] = [head[0], head[1], head[2], head[3]];
        let length = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
        let data_end = (at + 8).checked_add(length).filter(|data_end| *data_end <= end).ok_or("is cut short")?;
        // A chunk of an odd length is followed by one byte that is not its own; the very last one may go without it.
        let next = (data_end + (length & 1)).min(end);
        picture |= matches!(&kind, b"VP8 " | b"VP8L" | b"ANMF");
        if WEBP_KEPT.iter().any(|kept| **kept == kind) {
            let start = body.len();
            body.extend_from_slice(&bytes[at..data_end]);
            if length & 1 == 1 {
                body.push(0);
            }
            // The extended header says which of the optional chunks the file has: the two that were left out are no longer there.
            if &kind == b"VP8X" && length >= 1 {
                body[start + 8] &= !(0x08 | 0x04);
            }
        }
        at = next;
    }
    if !picture {
        return Err("holds no picture");
    }
    let mut out = Vec::with_capacity(body.len() + 12);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((body.len() + 4) as u32).to_le_bytes());
    out.extend_from_slice(b"WEBP");
    out.extend_from_slice(&body);
    Ok(out)
}

#[cfg(test)]
#[path = "strip_tests.rs"]
mod tests;
