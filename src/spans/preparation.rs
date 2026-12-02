//! Pixel-exact masks for staff-local curve and wedge component searches.
use super::{GrayImage, Staff, ink};

pub(super) fn curve_mask(
    source: &GrayImage,
    staff: &Staff,
    origin: [u32; 2],
    scale: f32,
    threshold: u8,
    local: &mut GrayImage,
) {
    let gap = staff.spacing();
    let [left, top] = origin;
    for (y, pixels) in local.rows_mut().enumerate() {
        let row = top as f32 + y as f32 / scale;
        let line = staff
            .lines
            .iter()
            .any(|line| (row - line).abs() < gap * 0.12);
        for (x, pixel) in pixels.enumerate() {
            // Only a dark pixel on a staff line needs the source-image
            // crossing test. All coordinates and rounding stay unchanged.
            pixel[0] = if pixel[0] < threshold
                && (!line || {
                    let column = left as f32 + x as f32 / scale;
                    ink(source, column, row - gap * 0.22) && ink(source, column, row + gap * 0.22)
                }) {
                0
            } else {
                255
            };
        }
    }
}

pub(super) fn open_wedge_mask(staff: &Staff, top: u32, scale: f32, local: &mut GrayImage) {
    let gap = staff.spacing();
    for (y, pixels) in local.rows_mut().enumerate() {
        let row = top as f32 + y as f32 / scale;
        let away_from_lines = staff
            .lines
            .iter()
            .all(|line| (row - line).abs() > gap * 0.16);
        for pixel in pixels {
            pixel[0] = if pixel[0] < 220 && away_from_lines {
                0
            } else {
                255
            };
        }
    }
}

#[cfg(test)]
mod tests;
