use super::plan::*;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum AnnotationShape {
    Circle { center: NormPoint, radius_px: f32 },
    /// Unlike point anchors, box edges are already in desktop points.
    Box { rect: SurfaceRect },
    Arrow { from: NormPoint, to: NormPoint },
    Label { at: NormPoint, text: String },
}

#[derive(Default)]
pub(crate) struct AnnotationScene {
    bounds: Option<SurfaceRect>,
    shapes: Vec<AnnotationShape>,
}

impl AnnotationScene {
    pub fn bounds(&self) -> Option<SurfaceRect> { self.bounds }
    pub fn shapes(&self) -> &[AnnotationShape] { &self.shapes }
    pub fn clear(&mut self) { *self = Self::default(); }

    pub fn append_annotations(&mut self, frame: SurfaceRect, mut incoming: Vec<AnnotationShape>) -> Result<(), SurfaceError> {
        if incoming.len() > 32 - self.shapes.len() { return Err(SurfaceError::TooManyShapes); }
        if incoming.is_empty() { return Ok(()); }
        frame.check()?;
        let old = self.bounds.unwrap_or(frame);
        let x = old.x.min(frame.x);
        let y = old.y.min(frame.y);
        let union = SurfaceRect {
            x, y, width: old.right().max(frame.right()) - x, height: old.bottom().max(frame.bottom()) - y,
        };
        union.check()?;
        // Stage both batches so a malformed final shape cannot leave a mixed coordinate system.
        let mut next = self.shapes.clone();
        for (batch, source) in [(&mut next, old), (&mut incoming, frame)] {
            let map = |p: &mut NormPoint| -> Result<(), SurfaceError> {
                let (px, py) = source.point(*p)?;
                if source != union {
                    p.u = ((px - x) / union.width).clamp(0.0, 1.0);
                    p.v = ((py - y) / union.height).clamp(0.0, 1.0);
                }
                Ok(())
            };
            for shape in batch {
                match shape {
                    AnnotationShape::Circle { center, radius_px } => {
                        if !radius_px.is_finite() || *radius_px <= 0.0 { return Err(SurfaceError::InvalidAnnotation); }
                        map(center)?;
                    }
                    AnnotationShape::Box { rect } => rect.check()?,
                    AnnotationShape::Arrow { from, to } => {
                        map(from)?;
                        map(to)?;
                    }
                    AnnotationShape::Label { at, text } => {
                        map(at)?;
                        *text = crate::graphemes::head(text, 120).to_owned();
                    }
                }
            }
        }
        next.extend(incoming);
        self.shapes = next;
        self.bounds = Some(union);
        Ok(())
    }
}
