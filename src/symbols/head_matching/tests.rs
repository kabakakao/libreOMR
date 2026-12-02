use super::*;
use crate::symbols::{self, StaffHeader, SymbolBounds, templates};
use image::{Luma, imageops};
use imageproc::template_matching::{MatchTemplateMethod, match_template};

// Original exhaustive matching and post-score predicates, intentionally separate
// from the production implementation to detect changes in score bits or order.
fn reference(
    image: &HeaderImage,
    staff: &Staff,
    holes: &[Notehead],
    template: &GrayImage,
    kind: HeadKind,
) -> Vec<(f32, Notehead)> {
    if template.width() > image.image.width() || template.height() > image.image.height() {
        return vec![];
    }
    let scores = match_template(
        &image.image,
        template,
        MatchTemplateMethod::CrossCorrelationNormalized,
    );
    let mut matches = Vec::new();
    for (x, y, quality) in scores.enumerate_pixels() {
        let quality = quality[0];
        let minimum = if kind == HeadKind::Filled { 0.82 } else { 0.74 };
        if !quality.is_finite() || quality < minimum {
            continue;
        }
        let center_x = image.left + (x as f32 + template.width() as f32 / 2.0) / image.scale;
        let center_y = image.top + (y as f32 + template.height() as f32 / 2.0) / image.scale;
        if symbols::notehead_is_excluded(staff, center_x, center_y) {
            continue;
        }
        let snapped_y = staff.y_at_pitch(staff.pitch_at(center_y));
        if (center_y - snapped_y).abs() > staff.spacing() * 0.22 {
            continue;
        }
        if kind == HeadKind::Filled
            && holes.iter().any(|hole| {
                (hole.x - center_x).abs() < staff.spacing() * 0.9
                    && (hole.y - center_y).abs() < staff.spacing() * 0.7
            })
        {
            continue;
        }
        matches.push((
            quality,
            Notehead {
                x: center_x,
                y: center_y,
                kind,
            },
        ));
    }
    matches
}

fn bits(matches: &[(f32, Notehead)]) -> Vec<(u32, u32, u32, HeadKind)> {
    matches
        .iter()
        .map(|(quality, head)| {
            (
                quality.to_bits(),
                head.x.to_bits(),
                head.y.to_bits(),
                head.kind,
            )
        })
        .collect()
}

fn fixture() -> (HeaderImage, Staff, Vec<Notehead>) {
    let mut image = GrayImage::new(280, 140);
    for (_, sizes) in templates::heads() {
        for (x, y) in [(0, 0), (40, 35), (100, 65), (170, 95), (255, 120)] {
            imageops::overlay(&mut image, &sizes[2], x, y);
        }
    }
    let staff = Staff {
        lines: [40.0, 50.0, 60.0, 70.0, 80.0],
        left: 0.0,
        right: 280.0,
        header: StaffHeader {
            key_bounds: vec![SymbolBounds {
                left: 42.0,
                top: 30.0,
                right: 65.0,
                bottom: 60.0,
            }],
            ..Default::default()
        },
    };
    let holes = vec![Notehead {
        x: 108.0,
        y: 70.0,
        kind: HeadKind::Open,
    }];
    (
        HeaderImage {
            image,
            left: 0.0,
            top: 0.0,
            scale: 1.0,
            staff_top: 40.0,
        },
        staff,
        holes,
    )
}

#[test]
fn early_filters_preserve_candidate_score_bits_coordinates_ties_and_order() {
    let (base, staff, holes) = fixture();
    let mut accepted = 0;
    for scale in [0.65, 1.0, 1.35] {
        for noise in [false, true] {
            let mut image = base.image.clone();
            if noise {
                // Include faint nonzero ink: an empty-window check must not use
                // the recognition threshold, and dense sums must retain grays.
                for (x, y, pixel) in image.enumerate_pixels_mut() {
                    if (x * 137 + y * 31) % 29 == 0 {
                        pixel[0] = ((x * 13 + y * 7) % 254 + 1) as u8;
                    }
                }
            }
            let prepared = HeaderImage {
                image,
                left: -1.7,
                top: 0.4,
                scale,
                staff_top: 40.0,
            };
            let mut local = staff.clone();
            local.lines = local.lines.map(|y| prepared.top + y / scale);
            local.left = prepared.left;
            local.right = prepared.left + 280.0 / scale;
            for bounds in &mut local.header.key_bounds {
                bounds.left = prepared.left + bounds.left / scale;
                bounds.right = prepared.left + bounds.right / scale;
                bounds.top = prepared.top + bounds.top / scale;
                bounds.bottom = prepared.top + bounds.bottom / scale;
            }
            let holes: Vec<_> = holes
                .iter()
                .map(|head| Notehead {
                    x: prepared.left + head.x / scale,
                    y: prepared.top + head.y / scale,
                    kind: head.kind,
                })
                .collect();
            let search = HeadSearch::new(&prepared, &local, &holes);
            for &(kind, ref sizes) in templates::heads() {
                for template in sizes {
                    let expected = reference(&prepared, &local, &holes, template, kind);
                    let actual = search.find(template, kind);
                    assert_eq!(
                        bits(&actual),
                        bits(&expected),
                        "{kind:?}, scale {scale}, noise {noise}"
                    );
                    accepted += expected.len();
                }
            }
        }
    }
    assert!(accepted > 20, "comparison must include accepted candidates");
}

#[test]
fn empty_gray_tiny_equal_size_and_threshold_edge_windows_match_dense_scores() {
    for value in [0, 1, 17, 127, 254, 255] {
        for (width, height) in [(1, 1), (12, 12), (13, 17)] {
            let prepared = HeaderImage {
                image: GrayImage::from_pixel(width, height, Luma([value])),
                left: 0.0,
                top: 0.0,
                scale: 1.0,
                staff_top: 0.0,
            };
            for top in [-0.00001, 0.0, 0.00001, 2.2, 2.20001] {
                let staff = Staff {
                    lines: [top, top + 10.0, top + 20.0, top + 30.0, top + 40.0],
                    left: 0.0,
                    right: width as f32,
                    header: Default::default(),
                };
                let search = HeadSearch::new(&prepared, &staff, &[]);
                for dimensions in [(1, 1), (width, height), (width + 1, height)] {
                    let template = GrayImage::from_fn(dimensions.0, dimensions.1, |x, y| {
                        Luma([if (x + y) % 3 == 0 { 0 } else { value }])
                    });
                    for kind in [HeadKind::Filled, HeadKind::Whole] {
                        assert_eq!(
                            bits(&search.find(&template, kind)),
                            bits(&reference(&prepared, &staff, &[], &template, kind))
                        );
                    }
                }
            }
        }
    }
}

fn reference_heads(binary: &GrayImage, staff: &Staff) -> Vec<Notehead> {
    let image = HeaderImage::region_with_margin(binary, staff, staff.right, 5.0);
    let holes = symbols::hollow_noteheads(binary, staff, &image);
    let mut matches = Vec::new();
    for &(kind, ref sizes) in templates::heads() {
        for template in sizes {
            matches.extend(reference(&image, staff, &holes, template, kind));
        }
    }
    matches.sort_by(|first, second| second.0.total_cmp(&first.0));
    let mut heads: Vec<Notehead> = Vec::new();
    for (_, head) in matches {
        if heads.iter().any(|other| {
            (other.x - head.x).abs() < staff.spacing() * 0.85
                && (other.y - head.y).abs() < staff.spacing() * 0.5
        }) {
            continue;
        }
        heads.push(head);
    }
    for hole in holes {
        if !heads.iter().any(|head| {
            (head.x - hole.x).abs() < staff.spacing() * 0.85
                && (head.y - hole.y).abs() < staff.spacing() * 0.65
        }) {
            heads.push(hole);
        }
    }
    heads
}

#[test]
fn final_heads_match_the_original_suppression_with_headers_and_ledger_notes() {
    let mut source = crate::recognition::demo_image();
    for (x, y, ledger) in [(820, 76, 84), (840, 368, 360)] {
        imageproc::drawing::draw_filled_ellipse_mut(&mut source, (x, y), 10, 6, Luma([0]));
        for column in x - 14..=x + 14 {
            source.put_pixel(column as u32, ledger, Luma([0]));
        }
        for row in y - 42..y {
            source.put_pixel((x + 9) as u32, row as u32, Luma([0]));
        }
    }
    imageproc::drawing::draw_filled_ellipse_mut(&mut source, (705, 124), 12, 7, Luma([0]));
    imageproc::drawing::draw_filled_ellipse_mut(&mut source, (705, 124), 8, 3, Luma([255]));
    for scale in [0.75, 1.0, 1.4] {
        let image = imageops::resize(
            &source,
            (source.width() as f32 * scale) as u32,
            (source.height() as f32 * scale) as u32,
            imageops::FilterType::Triangle,
        );
        let binary =
            imageproc::contrast::threshold(&image, 170, imageproc::contrast::ThresholdType::Binary);
        let mut staves: Vec<_> = [100.0, 280.0]
            .into_iter()
            .map(|top| Staff {
                lines: std::array::from_fn(|index| (top + index as f32 * 16.0) * scale),
                left: 60.0 * scale,
                right: 940.0 * scale,
                header: Default::default(),
            })
            .collect();
        for staff in &mut staves {
            staff.header = symbols::recognize_header(&binary, staff);
            for masked in [false, true] {
                let mut local = staff.clone();
                if masked {
                    local.header.key_bounds.push(SymbolBounds {
                        left: 310.0 * scale,
                        top: 0.0,
                        right: 430.0 * scale,
                        bottom: binary.height() as f32,
                    });
                }
                let expected = reference_heads(&binary, &local);
                let actual = symbols::recognize_noteheads(&binary, &local);
                let coords = |heads: Vec<Notehead>| {
                    heads
                        .into_iter()
                        .map(|head| (head.x.to_bits(), head.y.to_bits(), head.kind))
                        .collect::<Vec<_>>()
                };
                assert!(!expected.is_empty());
                assert_eq!(
                    coords(actual),
                    coords(expected),
                    "scale {scale}, masked {masked}"
                );
            }
        }
    }
}

#[test]
#[ignore = "manual notehead matcher timing; run with --ignored --nocapture --test-threads=1"]
fn notehead_matching_timing() {
    use std::{hint::black_box, time::Instant};
    let (base, staff, holes) = fixture();
    let mut image = GrayImage::new(1120, base.image.height());
    for x in [0, 280, 560, 840] {
        imageops::overlay(&mut image, &base.image, x, 0);
    }
    let prepared = HeaderImage { image, ..base };
    let measure = |dense: bool| {
        let start = Instant::now();
        for _ in 0..3 {
            let search = HeadSearch::new(&prepared, &staff, &holes);
            for &(kind, ref sizes) in templates::heads() {
                for template in sizes {
                    let actual = if dense {
                        reference(&prepared, &staff, &holes, template, kind)
                    } else {
                        search.find(template, kind)
                    };
                    black_box(actual);
                }
            }
        }
        start.elapsed()
    };
    for &(kind, ref sizes) in templates::heads() {
        let search = HeadSearch::new(&prepared, &staff, &holes);
        for template in sizes {
            assert_eq!(
                bits(&search.find(template, kind)),
                bits(&reference(&prepared, &staff, &holes, template, kind))
            );
        }
    }
    eprintln!(
        "three complete head-template searches: dense {:?}; filtered {:?}",
        measure(true),
        measure(false)
    );
}
