use super::*;
use image::Luma;

fn reference(source: &GrayImage, x: u32, y: u32, width: u32, height: u32) -> f32 {
    let mut sum = 0.0;
    for row in y..y + height {
        for column in x..x + width {
            let value = f32::from(source.get_pixel(column, row)[0]);
            sum += value * value;
        }
    }
    sum
}

#[test]
fn exact_limit_and_rounding_fallback_preserve_original_sum_bits() {
    let mut below = vec![64; 4095];
    below.extend([63, 11, 2, 1]);
    let at = vec![64; 4096];
    let mut above = at.clone();
    above.extend([1, 1, 1]);
    for (pixels, exact) in [
        (below, (1 << 24) - 1),
        (at, 1 << 24),
        (above, (1 << 24) + 3),
    ] {
        let image = GrayImage::from_raw(pixels.len() as u32, 1, pixels).unwrap();
        let energy = SquaredIntegral::new(&image);
        let window = energy.window(0, 0, image.width(), 1);
        assert_eq!(window.exact, exact);
        let expected = reference(&image, 0, 0, image.width(), 1);
        assert_eq!(window.ordered_sum().to_bits(), expected.to_bits());
        if exact > 1 << 24 {
            assert_ne!(
                expected.to_bits(),
                (exact as f32).to_bits(),
                "fixture must require fallback"
            );
        }
    }
}

#[test]
fn window_energies_match_dense_gray_and_binary_sums_including_edges_and_empty_windows() {
    for pattern in 0..4 {
        let source = GrayImage::from_fn(47, 43, |x, y| {
            Luma([match pattern {
                0 => 0,
                1 => 255,
                2 => {
                    if (x + y * 3) % 7 < 2 {
                        255
                    } else {
                        0
                    }
                }
                _ => ((x * 113 + y * 79) % 256) as u8,
            }])
        });
        let energy = SquaredIntegral::new(&source);
        for (width, height) in [(1, 1), (7, 9), (31, 29), (47, 43)] {
            for y in 0..=source.height() - height {
                for x in 0..=source.width() - width {
                    let window = energy.window(x, y, width, height);
                    let expected = reference(&source, x, y, width, height);
                    assert_eq!(window.is_empty(), expected == 0.0);
                    assert_eq!(
                        window.ordered_sum().to_bits(),
                        expected.to_bits(),
                        "pattern={pattern}, x={x}, y={y}, size={width}x{height}"
                    );
                }
            }
        }
    }
}

#[test]
fn integral_totals_above_u32_preserve_small_window_energies() {
    let source = GrayImage::from_pixel(400, 400, Luma([255]));
    let energy = SquaredIntegral::new(&source);
    assert!(energy.window(0, 0, 400, 400).exact > u64::from(u32::MAX));
    for (x, y) in [(0, 0), (1, 273), (387, 381)] {
        let window = energy.window(x, y, 13, 19);
        assert_eq!(
            window.ordered_sum().to_bits(),
            reference(&source, x, y, 13, 19).to_bits()
        );
    }
}
