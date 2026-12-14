//! A picture that a program leaves on the clipboard as a TIFF or a BMP (all that some Mac apps copy), kept as a PNG. Neither can be shown to an agent (they take PNG, JPEG, GIF and WebP) and the
//! Thread does not draw them, so a paste that kept it as it came (`pasted-49bc0fdce6a1.tiff`) went along as a file that nobody could look at.

use super::Picture;

/// The picture as a PNG, when it is a TIFF or a BMP that can be read; nothing for any other kind, and nothing for one that cannot be read (it goes along as it was, as it always did).
pub(super) fn in_png(picture: &Picture) -> Option<Picture> {
    let format = match picture.extension {
        "tiff" => image::ImageFormat::Tiff,
        "bmp" => image::ImageFormat::Bmp,
        _ => return None,
    };
    let decoded = image::load_from_memory_with_format(&picture.bytes, format).ok()?;
    let mut png = Vec::new();
    decoded.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).ok()?;
    Some(Picture { bytes: png, extension: "png" })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// A picture of three by two points in `format`: the colours differ from point to point, so that a picture that is read wrong is not the same.
    fn encoded(format: image::ImageFormat) -> Vec<u8> {
        let mut bytes = Vec::new();
        image::RgbaImage::from_fn(3, 2, |x, y| image::Rgba([x as u8 * 80, y as u8 * 120, 30, 255])).write_to(&mut Cursor::new(&mut bytes), format).unwrap();
        bytes
    }

    #[test]
    fn a_tiff_and_a_bmp_are_made_a_png_of_the_same_picture() {
        for (format, extension) in [(image::ImageFormat::Tiff, "tiff"), (image::ImageFormat::Bmp, "bmp")] {
            let picture = Picture { bytes: encoded(format), extension };
            let made = in_png(&picture).unwrap_or_else(|| panic!("a {extension} is made a PNG"));
            assert_eq!(made.extension, "png");
            assert!(made.bytes.starts_with(&[0x89, b'P', b'N', b'G']), "{extension}: it is a PNG");
            let was = image::load_from_memory_with_format(&picture.bytes, format).unwrap().into_rgba8();
            let now = image::load_from_memory_with_format(&made.bytes, image::ImageFormat::Png).unwrap().into_rgba8();
            assert_eq!((now.width(), now.height()), (3, 2), "{extension}");
            assert_eq!(now, was, "{extension}: the same points");
        }
    }

    #[test]
    fn a_picture_of_another_kind_and_one_that_cannot_be_read_are_left_as_they_are() {
        for extension in ["png", "jpg", "gif", "webp", "svg", "ico", "pnm", ""] {
            assert_eq!(in_png(&Picture { bytes: encoded(image::ImageFormat::Png), extension }), None, "{extension:?} is no kind that is made a PNG");
        }
        assert_eq!(in_png(&Picture { bytes: b"not a picture".to_vec(), extension: "tiff" }), None);
        assert_eq!(in_png(&Picture { bytes: Vec::new(), extension: "bmp" }), None);
        // The bytes of one kind named as the other are no picture of that kind.
        assert_eq!(in_png(&Picture { bytes: encoded(image::ImageFormat::Bmp), extension: "tiff" }), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_pasted_tiff_is_kept_as_a_png_file_and_one_that_cannot_be_read_as_it_came() {
        let scratch = crate::testkit::scratch::Scratch::new("pasted-png");
        let dir = scratch.path().to_path_buf();
        let tiff = Picture { bytes: encoded(image::ImageFormat::Tiff), extension: "tiff" };
        let path = super::super::keep_picture(&tiff, &dir).unwrap();
        assert!(path.extension().is_some_and(|extension| extension == "png"), "{path:?}");
        assert!(image::load_from_memory_with_format(&std::fs::read(&path).unwrap(), image::ImageFormat::Png).is_ok(), "the file is a PNG");
        assert_eq!(super::super::keep_picture(&tiff, &dir).unwrap(), path, "the same picture pasted twice is the one file");
        let broken = Picture { bytes: b"II*\0 not a tiff".to_vec(), extension: "tiff" };
        let kept = super::super::keep_picture(&broken, &dir).unwrap();
        assert!(kept.extension().is_some_and(|extension| extension == "tiff"), "{kept:?}");
        assert_eq!(std::fs::read(&kept).unwrap(), broken.bytes, "it goes along as it came");
    }
}
