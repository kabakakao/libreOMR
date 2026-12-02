use super::*;

fn all_images() -> Vec<&'static GrayImage> {
    let mut images = Vec::new();
    for family in accidentals() {
        images.extend(&family.images);
    }
    for direction in [-1, 1] {
        for family in flags(direction) {
            images.extend(&family.images);
        }
    }
    for (_, family) in heads() {
        images.extend(family);
    }
    images.extend(open_heads());
    for family in rests() {
        for (_, size) in &family.sizes {
            images.extend(size);
        }
    }
    images
}

#[test]
fn cached_templates_preserve_original_pixels_sizes_metadata_and_order() {
    for (cached, (value, character, anchor)) in accidentals().iter().zip([
        (-1, '\u{e260}', 0.78),
        (0, '\u{e261}', 0.5),
        (1, '\u{e262}', 0.5),
    ]) {
        let symbol = resized(&glyph(character), 26.0);
        let mut original = GrayImage::new(symbol.width() + 6, 32);
        imageops::overlay(&mut original, &symbol, 3, 3);
        assert_eq!(cached.value, value);
        assert_eq!(cached.anchor, (3.0 + 26.0 * anchor) / 32.0);
        assert_eq!(cached.images.len(), 7);
        for (image, height) in cached
            .images
            .iter()
            .zip([2.6, 2.8, 3.0, 3.2, 3.4, 3.6, 3.8])
        {
            assert_eq!(image, &resized(&original, height * UNIT));
        }
    }
    assert_eq!(accidentals().len(), 3);
    for (direction, base) in [(-1, 0xe240), (1, 0xe241)] {
        assert_eq!(flags(direction).len(), 4);
        for (index, family) in flags(direction).iter().enumerate() {
            let source = glyph(char::from_u32(base + index as u32 * 2).unwrap());
            let heights = [
                [2.4, 2.8, 3.2],
                [2.8, 3.2, 3.6],
                [3.2, 3.6, 4.0],
                [3.6, 4.0, 4.4],
            ][index];
            assert_eq!(family.count, index + 1);
            assert_eq!(family.images.len(), 3);
            for (image, height) in family.images.iter().zip(heights) {
                assert_eq!(image, &resized(&source, height * UNIT));
            }
        }
    }
    assert_eq!(heads().len(), 2);
    for ((kind, images), (expected_kind, character)) in heads().iter().zip([
        (HeadKind::Filled, '\u{e0a4}'),
        (HeadKind::Whole, '\u{e0a2}'),
    ]) {
        assert_eq!(*kind, expected_kind);
        assert_eq!(images.len(), 5);
        for (image, height) in images.iter().zip([0.65, 0.75, 0.85, 0.95, 1.05]) {
            let original = resized(&glyph(character), height * UNIT);
            let mut padded = GrayImage::new(original.width() + 4, original.height() + 4);
            imageops::overlay(&mut padded, &original, 2, 2);
            assert_eq!(image, &padded);
        }
    }
    assert_eq!(open_heads().len(), 5);
    for (image, height) in open_heads().iter().zip([0.65, 0.75, 0.85, 0.95, 1.05]) {
        assert_eq!(image, &resized(&glyph('\u{e0a3}'), height * UNIT));
    }
    let specifications = [
        (Duration::Whole, '\u{e4e3}', 3..=5, 1.2),
        (Duration::Half, '\u{e4e4}', 3..=5, 1.5),
        (Duration::Quarter, '\u{e4e5}', 26..=32, 0.5),
        (Duration::Eighth, '\u{e4e6}', 15..=23, 1.0),
        (Duration::Sixteenth, '\u{e4e7}', 23..=35, 0.5),
        (Duration::ThirtySecond, '\u{e4e8}', 31..=43, 0.0),
        (Duration::SixtyFourth, '\u{e4e9}', 40..=55, -0.5),
    ];
    assert_eq!(rests().len(), specifications.len());
    for (family, (duration, character, heights, position)) in rests().iter().zip(specifications) {
        assert_eq!(family.duration, duration);
        assert_eq!(family.position, position);
        assert_eq!(family.sizes.len(), heights.clone().count());
        for ((height, images), original_height) in family.sizes.iter().zip(heights) {
            assert_eq!(*height, original_height as f32 / 10.0);
            if matches!(duration, Duration::Whole | Duration::Half) {
                assert_eq!(images.len(), 4);
                for (image, width) in images.iter().zip([10, 12, 14, 16]) {
                    assert_eq!(
                        image,
                        &GrayImage::from_pixel(width, (height * UNIT).round() as u32, Luma([255]))
                    );
                }
            } else {
                assert_eq!(images, &[resized(&glyph(character), height * UNIT)]);
            }
        }
    }
    // The full fixed cache fits comfortably below a single scan thumbnail.
    assert!(
        all_images()
            .iter()
            .map(|image| image.as_raw().len())
            .sum::<usize>()
            < 128 * 1024
    );
}

#[test]
fn prepared_matching_keeps_exact_scores_ties_clipping_and_filtered_fallbacks() {
    for family in accidentals() {
        let character = match family.value {
            -1 => '\u{e260}',
            0 => '\u{e261}',
            _ => '\u{e262}',
        };
        let symbol = resized(&glyph(character), 26.0);
        let mut original = GrayImage::new(symbol.width() + 6, 32);
        imageops::overlay(&mut original, &symbol, 3, 3);
        let mut canvas = GrayImage::new(100, 70);
        imageops::overlay(&mut canvas, &family.images[2], 10, 12);
        imageops::overlay(&mut canvas, &family.images[2], 60, 12);
        let source = HeaderImage {
            image: canvas,
            left: 27.5,
            top: 41.25,
            scale: 0.75,
            staff_top: 20.0,
        };
        let blank = HeaderImage {
            image: GrayImage::new(100, 70),
            ..source
        };
        for source in [&source, &blank] {
            for search in [
                [-2.0, -3.0, 110.0, 75.0],
                [0.0, 0.0, 45.0, 70.0],
                [5.0, 4.0, 96.0, 60.0],
                [2.0, 1.0, 3.0, 2.0],
                [150.0, 1.0, 160.0, 20.0],
            ] {
                for reject_left in [false, true] {
                    let accept = |bounds: &SymbolBounds| !reject_left || bounds.left > 80.0;
                    let old = source.find_filtered(
                        &original,
                        &[2.6, 2.8, 3.0, 3.2, 3.4, 3.6, 3.8],
                        search,
                        accept,
                    );
                    let new = source.find_prepared_filtered(&family.images, search, accept);
                    let snapshot = |found: Match| (found.quality.to_bits(), found.bounds);
                    assert_eq!(old.map(snapshot), new.map(snapshot));
                }
            }
        }
    }
}

#[test]
#[ignore = "manual template preparation timing; run with --ignored --nocapture --test-threads=1"]
fn template_preparation_timing() {
    use std::{hint::black_box, time::Instant};
    let cold = Instant::now();
    let images = all_images();
    eprintln!(
        "{} cached images, {} pixel bytes, first initialization {:?}",
        images.len(),
        images
            .iter()
            .map(|image| image.as_raw().len())
            .sum::<usize>(),
        cold.elapsed()
    );
    let uncached = Instant::now();
    for _ in 0..100 {
        black_box(build_accidentals());
        black_box(build_flags(-1));
        black_box(build_flags(1));
        black_box(build_heads());
        black_box(build_rests());
        let source = glyph('\u{e0a3}');
        for height in [0.65, 0.75, 0.85, 0.95, 1.05] {
            black_box(resized(&source, height * UNIT));
        }
    }
    let uncached = uncached.elapsed();
    let cached = Instant::now();
    for _ in 0..100 {
        black_box(accidentals());
        black_box(flags(-1));
        black_box(flags(1));
        black_box(heads());
        black_box(open_heads());
        black_box(rests());
    }
    eprintln!(
        "100 preparation rounds: uncached {uncached:?}; cached {:?}",
        cached.elapsed()
    );
}
