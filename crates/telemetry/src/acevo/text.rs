//! Helpers for the fixed-size `char[N]` fields of the shared-memory pages.

use std::borrow::Cow;

/// Interprets a fixed-size `char[N]` field as a string.
///
/// The game writes C strings into fixed-size arrays that are not guaranteed to be NUL-terminated
/// in every slot, so the slice is cut at the first NUL and the remainder is decoded as
/// (lossily) UTF-8. Invalid UTF-8 is replaced with `U+FFFD` rather than failing, because a
/// partially written page must never make telemetry unusable.
pub fn c_str(bytes: &[u8]) -> Cow<'_, str> {
    let end = bytes.iter().position(|&byte| byte == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_string_without_nul() {
        assert_eq!(c_str(b"Monza"), "Monza");
    }

    #[test]
    fn stops_at_the_first_nul() {
        assert_eq!(c_str(b"Monza\0garbage"), "Monza");
    }

    #[test]
    fn handles_an_immediately_terminated_string() {
        assert_eq!(c_str(b"\0rest"), "");
    }

    #[test]
    fn replaces_invalid_utf8_lossily() {
        // 0xFF is never a valid UTF-8 lead byte; it must be replaced, not rejected.
        assert_eq!(c_str(&[b'a', 0xFF, b'b']), "a\u{FFFD}b");
    }

    #[test]
    fn handles_an_empty_slice() {
        assert_eq!(c_str(b""), "");
    }
}
