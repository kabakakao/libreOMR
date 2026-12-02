use super::*;
use crate::symbols::{HeaderImage, Match, SymbolBounds, UNIT, glyph, resized};
use image::{Luma, imageops};
use imageproc::template_matching::{MatchTemplateMethod, match_template};

#[test]
fn streamed_scores_match_dense_bits_order_zero_terms_gray_values_and_large_windows() {
    for pattern in 0..5 {
        let source = GrayImage::from_fn(41, 37, |x, y| {
            Luma([match pattern {
                0 => 0,
                1 => 1,
                2 => 255,
                3 => {
                    if (x + y * 3) % 7 < 2 {
                        255
                    } else {
                        0
                    }
                }
                _ => ((x * 113 + y * 79) % 256) as u8,
            }])
        });
        let search = CorrelationSearch::new(&source);
        for (width, height) in [(1, 1), (7, 9), (26, 29), (41, 37)] {
            for shape in 0..3 {
                let template = GrayImage::from_fn(width, height, |x, y| {
                    Luma([match shape {
                        0 => 0,
                        1 => 255,
                        _ => {
                            if (x + y) % 3 == 0 {
                                0
                            } else {
                                ((x * 37 + y * 13) % 255 + 1) as u8
                            }
                        }
                    }])
                });
                let expected = match_template(
                    &source,
                    &template,
                    MatchTemplateMethod::CrossCorrelationNormalized,
                );
                let expected: Vec<_> = expected
                    .enumerate_pixels()
                    .map(|(x, y, score)| (x, y, score[0].to_bits()))
                    .collect();
                let mut actual = Vec::new();
                search.for_each(&template, |x, y, score| {
                    actual.push((x, y, score.to_bits()))
                });
                assert_eq!(
                    actual, expected,
                    "pattern={pattern}, shape={shape}, size={width}x{height}"
                );
            }
        }
        let mut oversized = 0;
        search.for_each(&GrayImage::new(42, 37), |_, _, _| oversized += 1);
        assert_eq!(oversized, 0);
    }
}

// Original best-match scan, using imageproc's independent dense score image.
fn reference(
    image: &HeaderImage,
    templates: &[GrayImage],
    search: [f32; 4],
    accept: impl Fn(&SymbolBounds) -> bool,
) -> Option<Match> {
    let left = search[0].max(0.0) as u32;
    let top = search[1].max(0.0) as u32;
    let right = search[2].min(image.image.width() as f32).max(0.0) as u32;
    let bottom = search[3].min(image.image.height() as f32).max(0.0) as u32;
    if right <= left || bottom <= top {
        return None;
    }
    let source = imageops::crop_imm(&image.image, left, top, right - left, bottom - top).to_image();
    if source.pixels().all(|pixel| pixel[0] == 0) {
        return None;
    }
    let mut best: Option<Match> = None;
    for template in templates {
        if template.width() > source.width() || template.height() > source.height() {
            continue;
        }
        let scores = match_template(
            &source,
            template,
            MatchTemplateMethod::CrossCorrelationNormalized,
        );
        for (x, y, quality) in scores.enumerate_pixels() {
            let quality = quality[0];
            if !quality.is_finite() || best.as_ref().is_some_and(|best| best.quality >= quality) {
                continue;
            }
            let bounds = SymbolBounds {
                left: image.left + (left + x) as f32 / image.scale,
                top: image.top + (top + y) as f32 / image.scale,
                right: image.left + (left + x + template.width()) as f32 / image.scale,
                bottom: image.top + (top + y + template.height()) as f32 / image.scale,
            };
            if accept(&bounds) {
                best = Some(Match { quality, bounds });
            }
        }
    }
    best
}

#[test]
fn best_match_preserves_ties_clipping_zero_scores_and_rejected_leading_matches() {
    for character in [
        '\u{e050}', '\u{e062}', '\u{e069}', '\u{e084}', '\u{e262}', '\u{e521}',
    ] {
        let templates: Vec<_> = [2.0, 3.0, 4.0]
            .into_iter()
            .map(|height| resized(&glyph(character), height * UNIT))
            .collect();
        let mut canvas = GrayImage::new(110, 100);
        imageops::overlay(&mut canvas, &templates[1], 5, 7);
        imageops::overlay(&mut canvas, &templates[1], 60, 7);
        let source = HeaderImage {
            image: canvas,
            left: 27.5,
            top: 41.25,
            scale: 0.75,
            staff_top: 20.0,
        };
        for search in [
            [-2.0, -3.0, 120.0, 110.0],
            [0.0, 0.0, 50.0, 80.0],
            [5.0, 4.0, 96.0, 60.0],
            [2.0, 1.0, 3.0, 2.0],
            [150.0, 1.0, 160.0, 20.0],
        ] {
            for filter in 0..3 {
                let accept = |bounds: &SymbolBounds| match filter {
                    0 => true,
                    1 => bounds.left > 80.0,
                    _ => false,
                };
                let snapshot = |found: Match| (found.quality.to_bits(), found.bounds);
                assert_eq!(
                    source
                        .find_prepared_filtered(&templates, search, accept)
                        .map(snapshot),
                    reference(&source, &templates, search, accept).map(snapshot)
                );
            }
        }
        let zero = vec![GrayImage::new(7, 9)];
        let search = [0.0, 0.0, 110.0, 100.0];
        let accept = |bounds: &SymbolBounds| bounds.left > 80.0;
        let snapshot = |found: Match| (found.quality.to_bits(), found.bounds);
        assert_eq!(
            source
                .find_prepared_filtered(&zero, search, accept)
                .map(snapshot),
            reference(&source, &zero, search, accept).map(snapshot)
        );
    }
}
