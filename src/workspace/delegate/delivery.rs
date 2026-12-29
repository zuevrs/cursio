//! A session id is not an acknowledgement of its first turn. Accept only
//! the engine's nonqueued echo in the session we actually sent to.
use crate::assistant_grants::packet::{Attachment, REATTACH};
use crate::assistant_tasks::ports::{Failed, SelectedImage};
use crate::{atomic_file, kept_pictures};
use std::path::Path;

/// A private, uniquely named copy survives for Thread history under the
/// ordinary picture cache budget. Never write into a worker-controlled tree.
pub(super) struct Snapshot {
    pub(super) original: Attachment,
    path: String,
}

impl Snapshot {
    pub(super) fn stage(image: SelectedImage<'_>) -> Result<Self, Failed> {
        let unavailable = || Failed::Nothing(REATTACH.into());
        let extension = match image.attachment.mime.as_str() {
            "image/png" => "png",
            "image/jpeg" => "jpg",
            _ => return Err(unavailable()),
        };
        // The core checks the container and dimensions. Decode on the
        // background launch thread too, before opening a worker pane.
        if image::load_from_memory(image.bytes).is_err() { return Err(unavailable()) }
        let dir = kept_pictures::pasted_dir();
        atomic_file::private_folder(&dir).map_err(|_| unavailable())?;
        let token = crate::assistant_tasks::id::run_token();
        let path = dir.join(format!("delegated-{token}.{extension}"));
        if !atomic_file::write_new(&path, image.bytes, atomic_file::PRIVATE).map_err(|_| unavailable())? {
            return Err(unavailable());
        }
        kept_pictures::kept(&path, &dir);
        Ok(Self { original: image.attachment.clone(), path: path.to_str().ok_or_else(unavailable)?.to_owned() })
    }

    fn checked_path(&self) -> Result<String, String> {
        let copy = Attachment { path: self.path.clone(), ..self.original.clone() };
        copy.verified(Path::new(""))?;
        Ok(self.path.clone())
    }
}

pub(super) struct Brief {
    image: Option<Snapshot>,
    text: String,
    sent: Option<String>,
}

#[derive(PartialEq, Debug)]
pub(super) enum Step { Waiting, Received, Changed }

impl Brief {
    pub(super) fn new(text: String) -> Self { Self { text, sent: None, image: None } }

    pub(super) fn with_image(text: String, image: Option<Snapshot>) -> Self { Self { text, sent: None, image } }

    pub(super) fn submitted(&self) -> bool { self.sent.is_some() }

    pub(super) fn advance<'a>(
        &mut self, session: &str, ready: bool, mut turns: impl Iterator<Item = (&'a str, &'a [String])>,
        send: impl FnOnce(&str, Vec<String>) -> Result<bool, String>,
    ) -> Result<Step, String> {
        if let Some(sent) = &self.sent {
            if sent != session { return Ok(Step::Changed) }
            return Ok(match turns.next() {
                Some((text, files)) if text == self.text && self.image.as_ref().is_none_or(|image|
                    matches!(files, [path] if path == &image.path)) => Step::Received,
                Some(_) => Step::Changed,
                None => Step::Waiting,
            });
        }
        if turns.next().is_some() { return Ok(Step::Changed) }
        if ready {
            let files = self.image.as_ref().map(Snapshot::checked_path).transpose()?.into_iter().collect();
            if send(&self.text, files)? { self.sent = Some(session.to_string()); }
        }
        Ok(Step::Waiting)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_is_not_delivery_and_a_slow_receipt_never_duplicates_a_brief() {
        let mut brief = Brief::new("change".into());
        let idle = || std::iter::empty();
        assert_eq!(brief.advance("one", false, idle(), |_, _| panic!()), Ok(Step::Waiting));
        assert_eq!(brief.advance("one", true, idle(), |_, _| Ok(false)), Ok(Step::Waiting));
        assert!(!brief.submitted());
        assert_eq!(brief.advance("one", true, idle(), |s, files| Ok(s == "change" && files.is_empty())), Ok(Step::Waiting));
        assert!(brief.submitted());
        assert_eq!(brief.advance("one", true, idle(), |_, _| panic!()), Ok(Step::Waiting));
        assert_eq!(brief.advance("one", false, [("change", &[][..])].into_iter(), |_, _| panic!()), Ok(Step::Received));
    }

    #[test]
    fn a_staged_image_is_independent_of_its_source_and_checked_before_send() {
        let bytes = crate::term_images::encode_uncompressed_png(1, 1, 2, &[1, 2, 3]).unwrap();
        let attachment = Attachment { path: "parent.png".into(), mime: "image/png".into(),
            byte_len: bytes.len() as u64, sha256: crate::sha256::hex(&bytes) };
        let snapshot = Snapshot::stage(SelectedImage { attachment: &attachment, bytes: &bytes }).unwrap();
        let copy = snapshot.checked_path().unwrap();
        assert_ne!(copy, attachment.path);
        assert_eq!(std::fs::read(&copy).unwrap(), bytes);
        let other = crate::term_images::encode_uncompressed_png(1, 1, 2, &[4, 2, 3]).unwrap();
        atomic_file::write_quick(Path::new(&copy), &other, atomic_file::PRIVATE).unwrap();
        let mut brief = Brief::with_image("inspect".into(), Some(snapshot));
        assert!(brief.advance("child", true, std::iter::empty(), |_, _| panic!()).is_err());
        assert!(!brief.submitted());
        std::fs::remove_file(copy).unwrap();
    }

    #[test]
    fn only_the_approved_image_in_the_first_turn_acknowledges_delivery() {
        let original = Attachment { path: "parent.png".into(), mime: "image/png".into(), byte_len: 1, sha256: "1".repeat(64) };
        let snapshot = Snapshot { original, path: "snapshot.png".into() };
        let mut brief = Brief::with_image("inspect".into(), Some(snapshot));
        brief.sent = Some("child".into());
        let mut reply = |files: &[String]| brief.advance("child", false, [("inspect", files)].into_iter(), |_, _| panic!());
        assert_eq!(reply(&[]), Ok(Step::Changed));
        assert_eq!(reply(&["parent.png".into()]), Ok(Step::Changed));
        assert_eq!(reply(&["snapshot.png".into(), "extra.png".into()]), Ok(Step::Changed));
        assert_eq!(reply(&["snapshot.png".into()]), Ok(Step::Received));
    }

    #[test]
    fn refusal_an_existing_turn_and_a_foreign_receipt_cannot_start_the_task() {
        let mut brief = Brief::new("change".into());
        let denied = Err("changed".to_string());
        assert_eq!(brief.advance("one", true, std::iter::empty(), |_, _| denied.clone()), Err("changed".to_string()));
        assert!(!brief.submitted());
        assert_eq!(brief.advance("one", true, [("change", &[][..])].into_iter(), |_, _| panic!()), Ok(Step::Changed));
        brief.advance("one", true, std::iter::empty(), |_, _| Ok(true)).unwrap();
        assert_eq!(brief.advance("two", true, [("change", &[][..])].into_iter(), |_, _| panic!()), Ok(Step::Changed));
        assert_eq!(brief.advance("one", true, [("other", &[][..])].into_iter(), |_, _| panic!()), Ok(Step::Changed));
    }
}
