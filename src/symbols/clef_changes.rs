use super::*;
use crate::model::ClefChange;

/// Connected ink proposes compact searches; correlation and the clef's staff
/// anchor must both agree. This avoids sweeping every template over every bar.
pub(crate) fn recognize_clef_changes(
    binary: &GrayImage,
    staff: &Staff,
    staff_index: usize,
    bars: &[Barline],
) -> (Vec<ClefChange>, Vec<KeyChange>) {
    let gap = staff.spacing();
    if gap < 4.0 || staff.right - staff.left < gap * 8.0 {
        return (vec![], vec![]);
    }
    let image = HeaderImage::region_with_margin(binary, staff, staff.right, 3.0);
    let mask = imageproc::contrast::threshold(
        &image.image,
        127,
        imageproc::contrast::ThresholdType::Binary,
    );
    let labels = imageproc::region_labelling::connected_components(
        &mask,
        imageproc::region_labelling::Connectivity::Eight,
        Luma([0]),
    );
    let count = labels.pixels().map(|p| p[0]).max().unwrap_or(0) as usize;
    let mut boxes = vec![(u32::MAX, u32::MAX, 0, 0); count + 1];
    for (x, y, label) in labels.enumerate_pixels() {
        if label[0] != 0 {
            let b = &mut boxes[label[0] as usize];
            *b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y));
        }
    }
    let start = staff
        .header
        .symbol_bounds()
        .map(|b| b.right)
        .fold(staff.left + gap * 3.0, f32::max);
    let parts: Vec<_> = boxes
        .into_iter()
        .skip(1)
        .filter(|bounds| bounds.0 != u32::MAX)
        .filter(|&(l, t, r, b)| {
            let x = image.left + l as f32 / image.scale;
            x > start + gap * 0.3
                && (b - t + 1) as f32 <= UNIT * 8.2
                && (r - l + 1) as f32 <= UNIT * 4.0
                && bars.iter().any(|bar| {
                    bar.staff == staff_index && x >= bar.x - gap * 12.0 && x <= bar.x + gap * 3.0
                })
        })
        .collect();
    let mut found = Vec::new();
    for &(l, t, r, b) in &parts {
        for (clef, character, min_height, max_height, anchor, level, minimum) in [
            (Clef::Treble, '\u{e050}', 4.5, 8.2, 0.66, 3.0, 0.86),
            (Clef::Bass, '\u{e062}', 2.2, 4.3, 0.22, 1.0, 0.86),
            (Clef::Percussion, '\u{e069}', 1.3, 2.6, 0.5, 2.0, 0.92),
            (Clef::Percussion, '\u{e06a}', 1.3, 2.6, 0.5, 2.0, 0.92),
        ] {
            let h = (b - t + 1) as f32;
            if h < min_height * UNIT || h > max_height * UNIT {
                continue;
            }
            let mut right = r;
            // Bass dots and the second percussion stroke are disconnected.
            if clef != Clef::Treble {
                for &(a, c, d, e) in &parts {
                    if a > l
                        && a <= r + (UNIT * 1.5) as u32
                        && c >= t.saturating_sub(2)
                        && e <= b + 2
                        && d - l <= (UNIT * 4.0) as u32
                    {
                        right = right.max(d);
                    }
                }
            }
            let aspect = (right - l + 1) as f32 / h;
            if !(0.18..=1.5).contains(&aspect) {
                continue;
            }
            // Staff removal can split the bass curve into a large right-hand
            // contour and a few small fragments to its left and below.
            let extra: &[f32] = if clef == Clef::Bass {
                &[-1.0, 0.0, 1.0, 2.0, 4.0, 6.0]
            } else {
                &[-1.0, 0.0, 1.0, 2.0]
            };
            let heights: Vec<_> = extra.iter().map(|extra| (h + extra) / UNIT).collect();
            let padding = if clef == Clef::Bass { 10.0 } else { 3.0 };
            let template = glyph(character);
            for width in if clef == Clef::Treble {
                &[1.0, 0.9, 0.8][..]
            } else {
                &[1.0][..]
            } {
                let template = imageops::resize(
                    &template,
                    (template.width() as f32 * width).round() as u32,
                    template.height(),
                    FilterType::Triangle,
                );
                if let Some(candidate) = image
                    .find_filtered(
                        &template,
                        &heights,
                        [
                            l as f32 - padding,
                            t as f32 - padding,
                            right as f32 + padding + 1.0,
                            b as f32 + padding + 1.0,
                        ],
                        |bounds| {
                            (bounds.top + (bounds.bottom - bounds.top) * anchor
                                - (staff.lines[0] + gap * level))
                                .abs()
                                <= gap * 0.5
                        },
                    )
                    .filter(|candidate| candidate.quality >= minimum)
                {
                    found.push((candidate.quality, clef, candidate.bounds));
                }
            }
        }
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut changes: Vec<ClefChange> = Vec::new();
    for (_, clef, bounds) in found {
        if changes
            .iter()
            .any(|change| (change.x - bounds.left).abs() < gap)
        {
            continue;
        }
        changes.push(ClefChange {
            x: bounds.left,
            clef,
            bounds: Some(bounds),
            confirmed: false,
        });
    }
    changes.sort_by(|a, b| a.x.total_cmp(&b.x));
    let mut keys = Vec::new();
    for change in &mut changes {
        let mut local = staff.clone();
        local.left = change.x;
        local.right = (change.x + gap * 20.0).min(staff.right);
        align_local_staff(binary, &mut local);
        let header = StaffHeader {
            clef: change.clef,
            clef_bounds: change.bounds.clone(),
            ..Default::default()
        };
        change.clef = recognize_octave(binary, &local, header.clone()).clef;
        if change.clef != Clef::Percussion {
            let image = HeaderImage::region_with_margin(binary, &local, local.right, 3.0);
            let (key, bounds) = recognize_key(&image, &local, &header);
            if let Some(key_signature) = key {
                keys.push(KeyChange {
                    staff: staff_index,
                    x: bounds
                        .first()
                        .map_or(change.x + gap, |b| b.left - gap * 0.1),
                    key_signature,
                    bounds,
                    confirmed: false,
                });
            }
        }
    }
    (changes, keys)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_clefs_and_attached_keys_survive_scaling_without_accepting_notes_or_bars() {
        for scale in [0.75, 1.0, 1.4] {
            for clef in [Clef::Treble, Clef::Bass, Clef::Percussion, Clef::Unknown] {
                let mut image = GrayImage::from_pixel(600, 300, Luma([255]));
                for y in [100, 120, 140, 160, 180] {
                    for x in 20..580 {
                        image.put_pixel(x, y, Luma([0]));
                    }
                }
                for y in 100..=180 {
                    image.put_pixel(440, y, Luma([0]));
                }
                let (character, height, top) = match clef {
                    Clef::Bass => ('\u{e062}', 72.0, 98),
                    Clef::Percussion => ('\u{e069}', 40.0, 120),
                    _ => ('\u{e050}', 128.0, 74),
                };
                let template = resized(&glyph(character), height);
                if clef == Clef::Unknown {
                    imageproc::drawing::draw_filled_ellipse_mut(
                        &mut image,
                        (275, 180),
                        12,
                        7,
                        Luma([0]),
                    );
                    for y in 70..180 {
                        image.put_pixel(286, y, Luma([0]));
                    }
                    for y in 100..=180 {
                        image.put_pixel(420, y, Luma([0]));
                    }
                } else {
                    for (x, y, pixel) in template.enumerate_pixels() {
                        if pixel[0] > 127 {
                            image.put_pixel(260 + x, top + y, Luma([0]));
                        }
                    }
                }
                if clef == Clef::Treble {
                    let flat = resized(&glyph('\u{e260}'), 52.0);
                    for (index, position) in [2.0_f32, 0.5, 2.5, 1.0].into_iter().enumerate() {
                        for (x, y, pixel) in flat.enumerate_pixels() {
                            if pixel[0] > 127 {
                                image.put_pixel(
                                    310 + index as u32 * 22 + x,
                                    (100.0 + position * 20.0 - 52.0 * 0.78).round() as u32 + y,
                                    Luma([0]),
                                );
                            }
                        }
                    }
                }
                let image = imageops::resize(
                    &image,
                    (600.0 * scale) as u32,
                    (300.0 * scale) as u32,
                    FilterType::Triangle,
                );
                let binary = imageproc::contrast::threshold(
                    &image,
                    170,
                    imageproc::contrast::ThresholdType::Binary,
                );
                let staff = Staff {
                    lines: [100.0, 120.0, 140.0, 160.0, 180.0].map(|y| y * scale),
                    left: 20.0 * scale,
                    right: 580.0 * scale,
                    header: StaffHeader::default(),
                };
                let bars = [Barline {
                    staff: 0,
                    x: 440.0 * scale,
                    kind: crate::model::BarlineKind::Single,
                    confirmed: false,
                }];
                let (changes, keys) = recognize_clef_changes(&binary, &staff, 0, &bars);
                if clef == Clef::Unknown {
                    assert!(changes.is_empty(), "{scale}: {changes:?}");
                } else {
                    assert_eq!(changes.len(), 1, "{scale}: {clef:?}: {changes:?}");
                    assert_eq!(changes[0].clef, clef);
                    if clef == Clef::Treble {
                        assert_eq!(keys.len(), 1, "{scale}: {keys:?}");
                        assert_eq!(keys[0].key_signature.fifths, -4);
                    }
                }
            }
        }
    }
}
