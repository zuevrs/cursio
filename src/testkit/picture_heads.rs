//! The head of a picture file that says how big the picture is, as the tests of the image store make them: a JPEG and a WebP of the three kinds.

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
