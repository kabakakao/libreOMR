use super::*;
use crate::model::StaffHeader;
use image::{Luma, imageops};

// Original articulation cleanup, deliberately independent of the row filters.
fn reference(source: &GrayImage, staff: &Staff, left: u32, top: u32, image: &mut GrayImage) {
    let gap = staff.spacing();
    for (column, row, pixel) in image.enumerate_pixels_mut() {
        let source_x = left + column;
        let source_y = top + row;
        let on_line = staff
            .lines
            .iter()
            .any(|line| (*line - source_y as f32).abs() <= (gap * 0.12).max(1.0));
        let offset = (gap * 0.2).ceil() as u32;
        let crossing = source_y >= offset
            && source_y + offset < source.height()
            && source.get_pixel(source_x, source_y - offset)[0] == 0
            && source.get_pixel(source_x, source_y + offset)[0] == 0
            && source.get_pixel(source_x, source_y - 1)[0] == 0
            && source.get_pixel(source_x, source_y + 1)[0] == 0;
        let reach = (gap * 2.0).ceil() as u32;
        let continuous = source_x >= reach
            && source_x + reach < source.width()
            && source.get_pixel(source_x - reach, source_y)[0] == 0
            && source.get_pixel(source_x + reach, source_y)[0] == 0;
        if on_line && continuous && !crossing {
            pixel[0] = 255;
        }
    }
}

fn fixture(width: u32, height: u32, gap: f32, top: f32) -> (GrayImage, Staff) {
    let staff = Staff {
        lines: std::array::from_fn(|index| top + index as f32 * gap),
        left: 0.0,
        right: width as f32,
        header: StaffHeader::default(),
    };
    let mut image = GrayImage::from_pixel(width, height, Luma([255]));
    for y in 0..height {
        for x in 0..width {
            if staff
                .lines
                .iter()
                .any(|line| (*line - y as f32).abs() <= (gap * 0.12).max(1.0))
                || x % 53 < 3
            {
                image.put_pixel(x, y, Luma([0]));
            }
        }
    }
    (image, staff)
}

#[test]
fn row_cleanup_preserves_pixels_at_crossings_gray_values_fractional_lines_and_crop_edges() {
    for gap in [2.5, 8.0, 17.4, 35.5] {
        for top in [0.4, 47.8, 201.2] {
            let (mut source, staff) = fixture(257, 241, gap, top);
            for gray in [false, true] {
                if gray {
                    let mut seed = 41_u32;
                    for pixel in source.pixels_mut() {
                        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                        if seed >> 28 == 0 {
                            pixel[0] = [0, 17, 128, 170, 254, 255][(seed >> 20) as usize % 6];
                        }
                    }
                }
                for (left, top, width, height) in
                    [(0, 0, 257, 241), (3, 5, 251, 233), (32, 57, 91, 73)]
                {
                    let crop = imageops::crop_imm(&source, left, top, width, height).to_image();
                    let mut expected = crop.clone();
                    reference(&source, &staff, left, top, &mut expected);
                    let mut actual = crop;
                    remove_staff_lines(&source, &staff, left, top, &mut actual);
                    assert_eq!(
                        actual, expected,
                        "gap={gap}, gray={gray}, crop={left},{top}"
                    );
                }
            }
        }
    }
}

#[test]
#[ignore = "manual articulation image timing; run with --ignored --nocapture --test-threads=1"]
fn articulation_image_timing() {
    use std::{hint::black_box, time::Instant};
    let (source, staff) = fixture(6000, 600, 30.0, 180.0);
    let measure = |cleanup: fn(&GrayImage, &Staff, u32, u32, &mut GrayImage)| {
        let started = Instant::now();
        for _ in 0..26 {
            let mut image = source.clone();
            cleanup(&source, &staff, 0, 0, &mut image);
            black_box(image);
        }
        started.elapsed()
    };
    eprintln!(
        "26 staff cleanups: original={:?}, rows={:?}",
        measure(reference),
        measure(remove_staff_lines)
    );
}
