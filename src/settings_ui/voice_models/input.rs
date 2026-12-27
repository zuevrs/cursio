//! A draft never supplies missing values from another voice service.
#[derive(Debug, PartialEq)]
pub(super) enum Invalid {
    Port,
    Model,
}

pub(super) fn validate(port: &str, model: &str) -> Result<(u16, String), Invalid> {
    let port = port.trim();
    if !port.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Invalid::Port);
    }
    let port = port.parse::<u16>().ok().filter(|n| *n != 0).ok_or(Invalid::Port)?;
    if model.chars().any(char::is_control) || model.trim().is_empty() || model.trim().len() > 256 {
        return Err(Invalid::Model);
    }
    Ok((port, model.trim().to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_complete_local_pair_can_be_enabled() {
        for port in ["", "0", "65536", "-8", "+18", "1.5", "localhost:9", "8/route", "９"] {
            assert_eq!(validate(port, "model"), Err(Invalid::Port));
        }
        for model in ["", "   ", "a\0b", "q\r\n", &"é".repeat(129)] {
            assert_eq!(validate("65535", model), Err(Invalid::Model));
        }
        assert_eq!(validate(" 65535 ", "  group/模型:v2 "), Ok((65535, "group/模型:v2".into())));
        assert_eq!(validate("1", &"é".repeat(128)), Ok((1, "é".repeat(128))));
    }
}
