//! THROWAWAY (a `mock:` commit of design16_effort_slider, never merged by itself): the three drawings of step 1 from one binary.
//! `CURSIO_MOCK_EFFORT=today` keeps the list of rows beside the lit `Effort` row, `a` is the card of the video, `b` is the calm card (the top
//! stop is only a quiet mark: the name coming in, a soft light and the agent's mark on the handle, and NO moving cells).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    Today,
    A,
    B,
}

pub fn variant() -> Variant {
    use std::sync::OnceLock;
    static VARIANT: OnceLock<Variant> = OnceLock::new();
    *VARIANT.get_or_init(|| match std::env::var("CURSIO_MOCK_EFFORT").as_deref() {
        Ok("today") => Variant::Today,
        Ok("b") => Variant::B,
        _ => Variant::A,
    })
}
