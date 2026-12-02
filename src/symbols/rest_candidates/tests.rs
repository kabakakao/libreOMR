use super::RestCandidates;
use crate::symbols::*;

fn fixture(scale: f32, counted: bool) -> (GrayImage, Staff) {
    let mut image = GrayImage::from_pixel(1100, 260, Luma([255]));
    for row in [70, 90, 110, 130, 150] {
        for column in 20..1080 {
            image.put_pixel(column, row, Luma([0]));
        }
    }
    if counted {
        for row in 107..=113 {
            for column in 320..=520 {
                image.put_pixel(column, row, Luma([0]));
            }
        }
        for column in [320, 520] {
            for row in 90..=130 {
                image.put_pixel(column, row, Luma([0]));
            }
        }
        let digits = resized(&number(12), 42.0);
        for (x, y, pixel) in digits.enumerate_pixels() {
            if pixel[0] > 127 {
                image.put_pixel(420 - digits.width() / 2 + x, 15 + y, Luma([0]));
            }
        }
    } else {
        for (index, (character, height, top)) in [
            ('\u{e4e3}', 10.0, 90),
            ('\u{e4e4}', 10.0, 100),
            ('\u{e4e5}', 58.0, 80),
            ('\u{e4e6}', 38.0, 90),
            ('\u{e4e7}', 58.0, 80),
            ('\u{e4e8}', 76.0, 70),
            ('\u{e4e9}', 96.0, 60),
        ]
        .into_iter()
        .enumerate()
        {
            let symbol = resized(&glyph(character), height);
            for (x, y, pixel) in symbol.enumerate_pixels() {
                if pixel[0] > 127 {
                    image.put_pixel(220 + index as u32 * 110 + x, top + y, Luma([0]));
                }
            }
        }
    }
    let image = imageops::resize(
        &image,
        (image.width() as f32 * scale) as u32,
        (image.height() as f32 * scale) as u32,
        FilterType::Triangle,
    );
    let binary =
        imageproc::contrast::threshold(&image, 170, imageproc::contrast::ThresholdType::Binary);
    let staff = Staff {
        lines: [70.0, 90.0, 110.0, 130.0, 150.0].map(|y| y * scale),
        left: 20.0 * scale,
        right: 1080.0 * scale,
        header: StaffHeader {
            clef: Clef::Treble,
            clef_bounds: Some(SymbolBounds {
                left: 20.0 * scale,
                top: 10.0 * scale,
                right: 80.0 * scale,
                bottom: 220.0 * scale,
            }),
            ..Default::default()
        },
    };
    (binary, staff)
}

fn serialized(rests: &[Rest]) -> Vec<u8> {
    serde_json::to_vec(rests).unwrap()
}

#[test]
fn growing_symbol_masks_match_the_original_rest_pipeline_at_three_scales() {
    for scale in [0.75, 1.0, 1.4] {
        let (binary, mut staff) = fixture(scale, false);
        let cache = RestCandidates::new(&binary, &staff, 0);
        let original = reference_rests(&binary, &staff, 0);
        assert_eq!(
            original
                .iter()
                .map(|rest| rest.duration)
                .collect::<Vec<_>>(),
            Duration::ALL
        );
        assert_eq!(
            serialized(&recognize_rests(&binary, &staff, 0)),
            serialized(&original)
        );
        assert_eq!(
            serialized(&cache.recognize(&staff, 0)),
            serialized(&original)
        );
        for &index in &[0, 3, 6] {
            let rest = &original[index];
            let bounds = SymbolBounds {
                left: rest.x - staff.spacing() * 1.5,
                right: rest.x + staff.spacing() * 1.5,
                top: 0.0,
                bottom: binary.height() as f32,
            };
            if index == 3 {
                staff.header.clef_changes.push(crate::model::ClefChange {
                    x: rest.x,
                    clef: Clef::Percussion,
                    bounds: Some(bounds),
                    confirmed: false,
                });
            } else {
                staff.header.key_bounds.push(bounds);
            }
            assert_eq!(
                serialized(&cache.recognize(&staff, 0)),
                serialized(&reference_rests(&binary, &staff, 0)),
                "scale {scale}, mask {index}"
            );
        }
    }
}

#[test]
fn suppressed_alternatives_and_quality_ties_survive_until_new_masks_are_applied() {
    let binary = GrayImage::from_pixel(400, 220, Luma([255]));
    let mut staff = Staff {
        lines: [70.0, 90.0, 110.0, 130.0, 150.0],
        left: 0.0,
        right: 400.0,
        header: Default::default(),
    };
    let cache = RestCandidates {
        binary: &binary,
        geometry: super::geometry(&staff),
        staff_index: 0,
        exclusions: vec![],
        multimeasure: vec![],
        matches: vec![
            (
                0.90,
                Duration::Sixteenth,
                SymbolBounds {
                    left: 100.0,
                    right: 116.0,
                    top: 90.0,
                    bottom: 140.0,
                },
            ),
            (
                0.92,
                Duration::Eighth,
                SymbolBounds {
                    left: 102.0,
                    right: 114.0,
                    top: 112.0,
                    bottom: 140.0,
                },
            ),
            (
                0.95,
                Duration::Quarter,
                SymbolBounds {
                    left: 220.0,
                    right: 230.0,
                    top: 80.0,
                    bottom: 100.0,
                },
            ),
            (
                0.95,
                Duration::Quarter,
                SymbolBounds {
                    left: 224.0,
                    right: 234.0,
                    top: 80.0,
                    bottom: 100.0,
                },
            ),
        ],
    };
    let first = cache.recognize(&staff, 0);
    assert_eq!(
        first
            .iter()
            .map(|rest| (rest.duration, rest.x))
            .collect::<Vec<_>>(),
        [(Duration::Sixteenth, 108.0), (Duration::Quarter, 225.0)]
    );
    staff.header.key_bounds.extend([
        SymbolBounds {
            left: 106.0,
            right: 110.0,
            top: 114.0,
            bottom: 116.0,
        },
        SymbolBounds {
            left: 224.0,
            right: 226.0,
            top: 89.0,
            bottom: 91.0,
        },
    ]);
    let next = cache.recognize(&staff, 0);
    assert_eq!(
        next.iter()
            .map(|rest| (rest.duration, rest.x))
            .collect::<Vec<_>>(),
        [(Duration::Eighth, 108.0), (Duration::Quarter, 229.0)]
    );
}

#[test]
fn removed_masks_geometry_edits_and_reassigned_staff_indices_recompute_safely() {
    let (binary, staff) = fixture(1.0, false);
    let mut masked = staff.clone();
    masked.header.key_bounds.push(SymbolBounds {
        left: 520.0,
        right: 620.0,
        top: 0.0,
        bottom: 260.0,
    });
    let cache = RestCandidates::new(&binary, &masked, 0);
    assert_eq!(
        serialized(&cache.recognize(&staff, 0)),
        serialized(&reference_rests(&binary, &staff, 0))
    );
    assert!(
        cache
            .recognize(&staff, 0)
            .iter()
            .any(|rest| rest.duration == Duration::Eighth)
    );
    for case in 0..4 {
        let mut edited = masked.clone();
        let index = if case == 3 { 2 } else { 0 };
        match case {
            0 => edited.lines[0] += 0.25,
            1 => edited.left += 10.0,
            2 => edited.right -= 10.0,
            _ => {}
        }
        assert_eq!(
            serialized(&cache.recognize(&edited, index)),
            serialized(&reference_rests(&binary, &edited, index)),
            "case {case}"
        );
    }
}

#[test]
fn counted_multimeasure_rests_keep_the_original_priority_under_header_changes() {
    for scale in [0.75, 1.0, 1.4] {
        let (binary, mut staff) = fixture(scale, true);
        let cache = RestCandidates::new(&binary, &staff, 0);
        assert_eq!(cache.multimeasure.len(), 1, "scale {scale}");
        assert_eq!(cache.multimeasure[0].measures, Some(12));
        for masked in [false, true] {
            if masked {
                staff.header.clef = Clef::Percussion;
                staff.header.key_bounds.push(SymbolBounds {
                    left: 250.0 * scale,
                    right: 600.0 * scale,
                    top: 0.0,
                    bottom: binary.height() as f32,
                });
            }
            assert_eq!(
                serialized(&cache.recognize(&staff, 0)),
                serialized(&reference_rests(&binary, &staff, 0)),
                "scale {scale}, mask {masked}"
            );
        }
    }
}

#[test]
#[ignore = "manual rest recheck timing; run with --ignored --nocapture --test-threads=1"]
fn rest_candidate_recheck_timing() {
    use std::{hint::black_box, time::Instant};
    let (binary, mut staff) = fixture(1.0, false);
    let start = Instant::now();
    let cache = RestCandidates::new(&binary, &staff, 0);
    eprintln!(
        "initial preparation {:?}; {} candidates, {} raw candidate bytes",
        start.elapsed(),
        cache.matches.len(),
        cache.matches.capacity() * std::mem::size_of::<RestMatch>()
    );
    staff.header.key_bounds.push(SymbolBounds {
        left: 520.0,
        right: 620.0,
        top: 0.0,
        bottom: 260.0,
    });
    assert_eq!(
        serialized(&cache.recognize(&staff, 0)),
        serialized(&reference_rests(&binary, &staff, 0))
    );
    let start = Instant::now();
    for _ in 0..3 {
        black_box(reference_rests(&binary, &staff, 0));
    }
    let before = start.elapsed();
    let start = Instant::now();
    for _ in 0..3 {
        black_box(cache.recognize(&staff, 0));
    }
    eprintln!(
        "three rest rechecks: fresh {before:?}; reused {:?}",
        start.elapsed()
    );
}

fn reference_rests(binary: &GrayImage, staff: &Staff, staff_index: usize) -> Vec<Rest> {
    let image = HeaderImage::region(binary, staff, staff.right);
    let extended = HeaderImage::region_with_margin(binary, staff, staff.right, 3.0);
    let image_search = rest_matching::RestSearch::new(&image.image);
    let extended_search = rest_matching::RestSearch::new(&extended.image);
    let mut matches = Vec::new();
    for family in templates::rests() {
        let duration = family.duration;
        let position = family.position;
        // Tall, displaced rests need room below the staff. Keep the original
        // staff-line cleanup for the rectangular whole- and half-rest shapes.
        let (image, search) = if duration.flag_count() > 0 {
            (&extended, &extended_search)
        } else {
            (&image, &image_search)
        };
        for &(height, ref templates) in &family.sizes {
            for template in templates {
                if template.width() > image.image.width()
                    || template.height() > image.image.height()
                {
                    continue;
                }
                let top = (image.staff_top + (position - 0.35) * UNIT).max(0.0) as u32;
                let displacement = if duration.flag_count() > 0 { 2.0 } else { 0.0 };
                let bottom = ((image.staff_top + (position + displacement + height + 0.35) * UNIT)
                    as u32)
                    .min(image.image.height());
                if bottom - top < template.height() {
                    continue;
                }
                let minimum = match duration.flag_count() {
                    1 => 0.78,
                    2..=4 => 0.82,
                    _ => 0.86,
                };
                let bounds_at = |x, y| SymbolBounds {
                    left: image.left + x as f32 / image.scale,
                    top: image.top + y as f32 / image.scale,
                    right: image.left + (x + template.width()) as f32 / image.scale,
                    bottom: image.top + (y + template.height()) as f32 / image.scale,
                };
                let margin = if matches!(duration, Duration::Whole | Duration::Half) {
                    4
                } else {
                    2
                };
                let candidates = search.find(
                    template,
                    top..bottom,
                    margin,
                    if duration == Duration::Eighth { 7 } else { 3 },
                    minimum,
                    |x, y| {
                        let bounds = bounds_at(x, y);
                        let center = (
                            (bounds.left + bounds.right) / 2.0,
                            (bounds.top + bounds.bottom) / 2.0,
                        );
                        let relative_top = (bounds.top - staff.lines[0]) / staff.spacing();
                        if (duration == Duration::Whole && !(0.95..=1.3).contains(&relative_top))
                            || (duration == Duration::Half && !(1.4..=1.7).contains(&relative_top))
                        {
                            return false;
                        }
                        if staff
                            .header
                            .symbol_bounds()
                            .any(|symbol| symbol.contains(center.0, center.1))
                        {
                            return false;
                        }
                        true
                    },
                );
                for (x, y, quality) in candidates {
                    matches.push((quality, duration, bounds_at(x, y)));
                }
            }
        }
    }
    // A short template can match only the lower hooks of a longer rest.
    // Require comparable quality so a weak, oversized match cannot replace
    // a clearly recognized shorter rest.
    let complete_rests: Vec<_> = matches
        .iter()
        .filter(|(_, duration, _)| duration.flag_count() >= 2)
        .map(|(quality, duration, bounds)| (*quality, *duration, bounds.clone()))
        .collect();
    matches.retain(|(quality, duration, bounds)| {
        duration.flag_count() == 0
            || !complete_rests
                .iter()
                .any(|(full_quality, full_duration, full)| {
                    full_duration.flag_count() > duration.flag_count()
                        && *full_quality >= *quality - 0.03
                        && ((full.left + full.right - bounds.left - bounds.right) / 2.0).abs()
                            < staff.spacing() * 0.8
                        && bounds.top >= full.top - staff.spacing() * 0.25
                        && bounds.bottom < full.bottom + staff.spacing() * 0.25
                })
    });
    matches.sort_by(|first, second| second.0.total_cmp(&first.0));
    let mut rests = recognize_multimeasure_rests(binary, staff, staff_index);
    for (_, duration, bounds) in matches {
        let x = (bounds.left + bounds.right) / 2.0;
        let y = (bounds.top + bounds.bottom) / 2.0;
        if rests
            .iter()
            .any(|rest| (rest.x - x).abs() < staff.spacing() * 1.3)
        {
            continue;
        }
        rests.push(Rest {
            x,
            y,
            staff: staff_index,
            voice: 1,
            duration,
            tuplet: None,
            dots: 0,
            measures: None,
            fermata: false,
            confirmed: false,
            bounds: Some(bounds),
        });
    }
    rests.sort_by(|first, second| first.x.total_cmp(&second.x));
    rests
}
