//! Pure geometry for the Windows pointer fallback.
//!
//! Kept free of Windows and UI Automation calls so the centre/empty-box rules
//! run on every host, not only in a Windows VM.

/// Clicks the centre of a non-empty rectangle, given its corners.
///
/// Returns `None` for a zero-width or zero-height rectangle, which has no
/// meaningful click point.
pub(crate) fn click_point(left: i32, top: i32, right: i32, bottom: i32) -> Option<(i32, i32)> {
    let width = right - left + 1;
    let height = bottom - top + 1;
    if width <= 0 || height <= 0 {
        return None;
    }
    Some((left + width / 2, top + height / 2))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn click_point_uses_centre() {
        assert_eq!(click_point(10, 20, 30, 39), Some((20, 30)));
    }

    #[test]
    fn click_point_refuses_empty_rect() {
        assert_eq!(click_point(5, 5, 4, 4), None);
    }
}
