use super::*;
use crate::model::StaffHeader;
use image::{Luma, imageops};

// Original per-pixel loops, retained independently of the row-based helpers.
fn original_curve_mask(
    source: &GrayImage,
    staff: &Staff,
    [left, top]: [u32; 2],
    scale: f32,
    threshold: u8,
    local: &mut GrayImage,
) {
    let gap = staff.spacing();
    for (x, y, pixel) in local.enumerate_pixels_mut() {
        let row = top as f32 + y as f32 / scale;
        let column = left as f32 + x as f32 / scale;
        let line = staff
            .lines
            .iter()
            .any(|line| (row - line).abs() < gap * 0.12);
        let crossing =
            ink(source, column, row - gap * 0.22) && ink(source, column, row + gap * 0.22);
        pixel[0] = if pixel[0] < threshold && (!line || crossing) {
            0
        } else {
            255
        };
    }
}

fn original_open_wedge_mask(staff: &Staff, top: u32, scale: f32, local: &mut GrayImage) {
    let gap = staff.spacing();
    for (_, y, pixel) in local.enumerate_pixels_mut() {
        let row = top as f32 + y as f32 / scale;
        pixel[0] = if pixel[0] < 220
            && staff
                .lines
                .iter()
                .all(|line| (row - line).abs() > gap * 0.16)
        {
            0
        } else {
            255
        };
    }
}

fn staff(gap: f32) -> Staff {
    Staff {
        lines: std::array::from_fn(|index| 23.25 + index as f32 * gap),
        left: 0.0,
        right: 280.0,
        header: StaffHeader::default(),
    }
}

#[test]
fn curve_and_hairpin_masks_preserve_every_pixel_threshold_crossing_and_crop_edge() {
    for pattern in 0..4 {
        let source = GrayImage::from_fn(280, 300, |x, y| {
            Luma([match pattern {
                0 => 255,
                1 => 0,
                2 => ((x * 113 + y * 79) % 256) as u8,
                _ => {
                    if x % 17 < 3 || y % 19 == 0 {
                        0
                    } else {
                        255
                    }
                }
            }])
        });
        for gap in [2.5, 8.0, 17.4, 35.5] {
            let staff = staff(gap);
            for scale in [12.0 / gap, 16.0 / gap] {
                for origin in [[0, 0], [31, 19], [270, 290]] {
                    let samples = [
                        // Includes every gray value and both exact thresholds.
                        GrayImage::from_fn(257, 67, |x, y| Luma([((x + y * 7) % 256) as u8])),
                        imageops::resize(&source, 137, 95, imageops::FilterType::Triangle),
                    ];
                    for sample in samples {
                        for threshold in [180, 220] {
                            let mut expected = sample.clone();
                            original_curve_mask(
                                &source,
                                &staff,
                                origin,
                                scale,
                                threshold,
                                &mut expected,
                            );
                            let mut actual = sample.clone();
                            curve_mask(&source, &staff, origin, scale, threshold, &mut actual);
                            assert_eq!(
                                actual, expected,
                                "pattern={pattern}, gap={gap}, origin={origin:?}, scale={scale}, threshold={threshold}"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn open_wedge_masks_preserve_gray_values_and_strict_line_boundaries() {
    let sample = GrayImage::from_fn(257, 103, |x, y| Luma([((x + y * 7) % 256) as u8]));
    for gap in [2.5, 8.0, 17.4, 35.5] {
        for top in [0, 19, 290] {
            let mut staff = staff(gap);
            for scale in [12.0 / gap, 16.0 / gap] {
                // Include exact line boundaries, not only interior rows.
                for offset in [0.0, gap * 0.16, -gap * 0.16] {
                    staff.lines = std::array::from_fn(|index| {
                        top as f32 + 7.0 / scale + index as f32 * gap + offset
                    });
                    let mut expected = sample.clone();
                    original_open_wedge_mask(&staff, top, scale, &mut expected);
                    let mut actual = sample.clone();
                    open_wedge_mask(&staff, top, scale, &mut actual);
                    assert_eq!(actual, expected, "gap={gap}, top={top}, scale={scale}");
                }
            }
        }
    }
}
