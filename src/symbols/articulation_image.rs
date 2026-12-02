//! Pixel-exact staff-line cleanup for articulation component searches.
use crate::model::Staff;
use image::GrayImage;

pub(super) fn remove_staff_lines(
    source: &GrayImage,
    staff: &Staff,
    left: u32,
    top: u32,
    image: &mut GrayImage,
) {
    let gap = staff.spacing();
    let tolerance = (gap * 0.12).max(1.0);
    let offset = (gap * 0.2).ceil() as u32;
    let reach = (gap * 2.0).ceil() as u32;
    for (row, pixels) in image.rows_mut().enumerate() {
        let source_y = top + row as u32;
        if !staff
            .lines
            .iter()
            .any(|line| (*line - source_y as f32).abs() <= tolerance)
        {
            continue;
        }
        for (column, pixel) in pixels.enumerate() {
            // Cleanup can only replace a pixel with white. Preserve all other
            // original values, including gray pixels if called before thresholding.
            if pixel[0] == 255 {
                continue;
            }
            let source_x = left + column as u32;
            let continuous = source_x >= reach
                && source_x + reach < source.width()
                && source.get_pixel(source_x - reach, source_y)[0] == 0
                && source.get_pixel(source_x + reach, source_y)[0] == 0;
            if !continuous {
                continue;
            }
            let crossing = source_y >= offset
                && source_y + offset < source.height()
                && source.get_pixel(source_x, source_y - offset)[0] == 0
                && source.get_pixel(source_x, source_y + offset)[0] == 0
                && source.get_pixel(source_x, source_y - 1)[0] == 0
                && source.get_pixel(source_x, source_y + 1)[0] == 0;
            if !crossing {
                pixel[0] = 255;
            }
        }
    }
}

#[cfg(test)]
mod tests;
