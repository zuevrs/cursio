//! The head of a picture file that says how big the picture is, as the tests of the image store make them: a JPEG and a WebP of the three kinds, and the PNG, GIF and BMP that say a size no decoder could make room for, and the GIF and WebP that move and say a screen for each of their frames.

/// The head of a JPEG file, with a frame (`SOF0`, or `SOF2` where `progressive`) that says `width` by `height`, and a little of what follows a head.
pub fn jpeg(width: u16, height: u16, progressive: bool) -> Vec<u8> {
    let mut file = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F', 0, 1, 1, 0, 0, 1, 0, 1, 0, 0];
    file.extend([0xFF, if progressive { 0xC2 } else { 0xC0 }, 0x00, 0x11, 8]);
    file.extend(height.to_be_bytes());
    file.extend(width.to_be_bytes());
    file.extend([3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1]);
    file.extend([0xFF, 0xDA, 0x00, 0x0C, 3, 1, 0, 2, 0x11, 3, 0x11, 0, 63, 0]);
    file.extend([0x12; 64]);
    file
}

/// The head of a WebP file of the three kinds (`VP8X`, the extended one, `VP8L`, lossless, and `VP8 `, lossy) that says `width` by `height`.
pub fn webp(kind: &str, width: u32, height: u32) -> Vec<u8> {
    let mut file = b"RIFF\x40\0\0\0WEBP".to_vec();
    match kind {
        "VP8X" => {
            file.extend(b"VP8X\x0a\0\0\0\0\0\0\0");
            file.extend(&(width - 1).to_le_bytes()[..3]);
            file.extend(&(height - 1).to_le_bytes()[..3]);
        }
        "VP8L" => {
            file.extend(b"VP8L\x40\0\0\0\x2f");
            file.extend(((width - 1) | ((height - 1) << 14)).to_le_bytes());
        }
        _ => {
            file.extend(b"VP8 \x40\0\0\0\0\0\0\x9d\x01\x2a");
            file.extend((width as u16).to_le_bytes());
            file.extend((height as u16).to_le_bytes());
        }
    }
    file.extend([0; 40]);
    file
}

/// A PNG whose header says `width` by `height` (the checksum of every chunk is right, as a reader of the header asks it) and that has nothing of that size after it: a picture that no decoder could make.
pub fn png(width: u32, height: u32) -> Vec<u8> {
    fn chunk(file: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        file.extend((data.len() as u32).to_be_bytes());
        let from = file.len();
        file.extend(kind);
        file.extend(data);
        let mut crc = 0xffff_ffff_u32;
        for &byte in &file[from..] {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = if crc & 1 != 0 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 };
            }
        }
        file.extend((!crc).to_be_bytes());
    }
    let mut file = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = [0_u8; 13];
    header[..4].copy_from_slice(&width.to_be_bytes());
    header[4..8].copy_from_slice(&height.to_be_bytes());
    header[8..].copy_from_slice(&[8, 6, 0, 0, 0]);
    chunk(&mut file, b"IHDR", &header);
    chunk(&mut file, b"IDAT", &[0x78, 0x9c, 0x63, 0, 0, 0, 5, 0, 1]);
    chunk(&mut file, b"IEND", &[]);
    file
}

/// A GIF of one pixel whose screen says `width` by `height`.
pub fn gif(width: u16, height: u16) -> Vec<u8> {
    let mut file = vec![
        0x47, 0x49, 0x46, 0x38, 0x39, 0x61, 1, 0, 1, 0, 0x80, 0, 0, 0xff, 0xff, 0xff, 0, 0, 0, 0x21, 0xf9, 4, 1, 0, 0, 0, 0, 0x2c, 0, 0, 0, 0, 1, 0, 1, 0, 0, 2, 2, 0x44, 1, 0, 0x3b,
    ];
    file[6..8].copy_from_slice(&width.to_le_bytes());
    file[8..10].copy_from_slice(&height.to_le_bytes());
    file
}

/// The head of a BMP of 24 bits a pixel that says `width` by `height`, and nothing after it.
pub fn bmp(width: i32, height: i32) -> Vec<u8> {
    let mut file = b"BM".to_vec();
    file.extend(54_u32.to_le_bytes());
    file.extend([0; 4]);
    file.extend(54_u32.to_le_bytes());
    file.extend(40_u32.to_le_bytes());
    file.extend(width.to_le_bytes());
    file.extend(height.to_le_bytes());
    file.extend([1, 0, 24, 0]);
    file.extend([0; 24]);
    file
}

/// A GIF whose screen says `width` by `height` and that has `frames` frames of one pixel: a hundred bytes or so for each, and a picture of the whole screen for each when it is decoded.
pub fn gif_of_frames(width: u16, height: u16, frames: usize) -> Vec<u8> {
    let mut file = b"GIF89a".to_vec();
    file.extend(width.to_le_bytes());
    file.extend(height.to_le_bytes());
    file.extend([0x80, 0, 0, 0, 0, 0, 0xff, 0xff, 0xff]);
    for _ in 0..frames {
        file.extend([0x21, 0xf9, 4, 0, 10, 0, 0, 0]);
        file.extend([0x2c, 0, 0, 0, 0, 1, 0, 1, 0, 0]);
        file.extend([2, 2, 0x44, 1, 0]);
    }
    file.push(0x3b);
    file
}

/// An animated WebP whose canvas says `width` by `height` and that has `frames` frames of one pixel (a real one-pixel lossless picture in each).
pub fn webp_of_frames(width: u32, height: u32, frames: usize) -> Vec<u8> {
    let mut body = b"WEBPVP8X".to_vec();
    body.extend(10_u32.to_le_bytes());
    body.extend([0x02, 0, 0, 0]);
    body.extend(&(width - 1).to_le_bytes()[..3]);
    body.extend(&(height - 1).to_le_bytes()[..3]);
    body.extend(b"ANIM");
    body.extend(6_u32.to_le_bytes());
    body.extend([0; 6]);
    for _ in 0..frames {
        body.extend(b"ANMF");
        body.extend(40_u32.to_le_bytes());
        // Where the frame is (two places), its size less one (two sizes), how long it stays (three bytes) and how it is put (one).
        body.extend([0; 12]);
        body.extend([10, 0, 0, 0]);
        body.extend(b"VP8L");
        body.extend(16_u32.to_le_bytes());
        body.extend([0x2f, 0, 0, 0, 0x10, 0xcd, 0x55, 0x20, 0x22, 0x02, 0xa5, 0xa8, 0x7d, 0x15, 0x22, 0x01]);
    }
    let mut file = b"RIFF".to_vec();
    file.extend((body.len() as u32).to_le_bytes());
    file.extend(body);
    file
}
