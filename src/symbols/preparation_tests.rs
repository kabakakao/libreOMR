use super::*;

// Original pixel-by-pixel implementation, retained as an independent oracle.
fn reference(binary: &GrayImage, staff: &Staff, right: f32, margin: f32) -> HeaderImage {
    let gap = staff.spacing();
    let left = staff.left.max(0.0) as u32;
    let top = (staff.lines[0] - margin * gap).max(0.0) as u32;
    let right = right.min(staff.right).min(binary.width() as f32) as u32;
    let bottom = (staff.lines[4] + margin * gap).min(binary.height() as f32) as u32;
    let source = imageops::crop_imm(binary, left, top, right - left, bottom - top).to_image();
    let mut ink = source.clone();
    let offset = (gap * 0.2).ceil() as u32;
    for (x, y, pixel) in ink.enumerate_pixels_mut() {
        let line = staff
            .lines
            .iter()
            .any(|line| (*line - (top + y) as f32).abs() <= (gap * 0.12).max(1.0))
            || (margin > 2.0 && {
                let relative = ((top + y) as f32 - staff.lines[0]) / gap;
                (relative - relative.round()).abs() * gap <= (gap * 0.12).max(1.0)
            });
        let crossing = y >= offset
            && y + offset < source.height()
            && if margin > 2.0 {
                source.get_pixel(x, y - offset)[0] == 0 || source.get_pixel(x, y + offset)[0] == 0
            } else {
                source.get_pixel(x, y - offset)[0] == 0 && source.get_pixel(x, y + offset)[0] == 0
            };
        pixel[0] = if source.get_pixel(x, y)[0] == 0 && (!line || crossing) {
            255
        } else {
            0
        };
    }
    let scale = UNIT / gap;
    let image = imageops::resize(
        &ink,
        (ink.width() as f32 * scale).round().max(1.0) as u32,
        (ink.height() as f32 * scale).round().max(1.0) as u32,
        FilterType::Triangle,
    );
    HeaderImage {
        image,
        left: left as f32,
        top: top as f32,
        scale,
        staff_top: (staff.lines[0] - top as f32) * scale,
    }
}

#[test]
fn row_preparation_preserves_pixels_and_coordinates_at_clipped_borders_and_scales() {
    let mut image = GrayImage::new(257, 241);
    let mut seed = 41_u32;
    for pixel in image.pixels_mut() {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        pixel[0] = [0, 0, 17, 128, 170, 254, 255, 255][(seed >> 24) as usize % 8];
    }
    for gap in [2.5, 8.0, 17.4, 35.5] {
        for top in [2.4, 241.0 - gap * 4.0 - 2.2] {
            for left in [-3.4, 13.3] {
                for right in [252.9, 280.0] {
                    let staff = Staff {
                        left,
                        right,
                        lines: std::array::from_fn(|i| top + i as f32 * gap),
                        header: StaffHeader::default(),
                    };
                    for margin in [0.0, 2.0, 3.0, 4.0, 5.0] {
                        let old = reference(&image, &staff, right, margin);
                        let new = HeaderImage::region_with_margin(&image, &staff, right, margin);
                        assert_eq!(
                            new.image, old.image,
                            "gap {gap}, top {top}, left {left}, right {right}, margin {margin}"
                        );
                        assert_eq!(
                            [
                                new.left.to_bits(),
                                new.top.to_bits(),
                                new.scale.to_bits(),
                                new.staff_top.to_bits()
                            ],
                            [
                                old.left.to_bits(),
                                old.top.to_bits(),
                                old.scale.to_bits(),
                                old.staff_top.to_bits()
                            ]
                        );
                    }
                }
            }
        }
    }
}

#[test]
#[ignore = "manual image preparation timing; run with --ignored --nocapture --test-threads=1"]
fn image_preparation_timing() {
    use std::{hint::black_box, time::Instant};
    let image = GrayImage::from_fn(1200, 1100, |x, y| {
        Luma([if (x * 31 + y * 17) % 19 < 4 { 0 } else { 255 }])
    });
    let staff = Staff {
        left: 20.0,
        right: 1180.0,
        lines: [350.0, 385.0, 420.0, 455.0, 490.0],
        header: StaffHeader::default(),
    };
    assert_eq!(
        reference(&image, &staff, staff.right, 5.0).image,
        HeaderImage::region_with_margin(&image, &staff, staff.right, 5.0).image
    );
    let old = Instant::now();
    for _ in 0..50 {
        black_box(reference(&image, &staff, staff.right, 5.0));
    }
    let old = old.elapsed();
    let new = Instant::now();
    for _ in 0..50 {
        black_box(HeaderImage::region_with_margin(
            &image,
            &staff,
            staff.right,
            5.0,
        ));
    }
    eprintln!(
        "50 image preparations: original {old:?}; row-wise {:?}",
        new.elapsed()
    );
}
