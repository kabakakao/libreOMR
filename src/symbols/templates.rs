//! Fixed-size, immutable recognition templates shared across pages and workers.
use super::*;

#[cfg(test)]
mod tests;

pub(super) struct AccidentalTemplates {
    pub value: i8,
    pub anchor: f32,
    pub images: Vec<GrayImage>,
}

pub(super) struct FlagTemplates {
    pub count: usize,
    pub images: Vec<GrayImage>,
}

pub(super) struct RestTemplates {
    pub duration: Duration,
    pub position: f32,
    pub sizes: Vec<(f32, Vec<GrayImage>)>,
}

pub(super) fn accidentals() -> &'static [AccidentalTemplates] {
    static CACHE: OnceLock<Vec<AccidentalTemplates>> = OnceLock::new();
    CACHE.get_or_init(build_accidentals)
}

fn build_accidentals() -> Vec<AccidentalTemplates> {
    [
        (-1, '\u{e260}', 0.78),
        (0, '\u{e261}', 0.5),
        (1, '\u{e262}', 0.5),
    ]
    .into_iter()
    .map(|(value, character, anchor)| {
        let symbol = resized(&glyph(character), 26.0);
        let mut padded = GrayImage::new(symbol.width() + 6, 32);
        imageops::overlay(&mut padded, &symbol, 3, 3);
        AccidentalTemplates {
            value,
            anchor: (3.0 + 26.0 * anchor) / 32.0,
            images: [2.6, 2.8, 3.0, 3.2, 3.4, 3.6, 3.8]
                .into_iter()
                .map(|height| resized(&padded, height * UNIT))
                .collect(),
        }
    })
    .collect()
}

pub(super) fn flags(direction: i32) -> &'static [FlagTemplates] {
    static CACHE: [OnceLock<Vec<FlagTemplates>>; 2] = [OnceLock::new(), OnceLock::new()];
    CACHE[usize::from(direction >= 0)].get_or_init(|| build_flags(direction))
}

fn build_flags(direction: i32) -> Vec<FlagTemplates> {
    let specifications = if direction < 0 {
        [
            (1, '\u{e240}', [2.4, 2.8, 3.2]),
            (2, '\u{e242}', [2.8, 3.2, 3.6]),
            (3, '\u{e244}', [3.2, 3.6, 4.0]),
            (4, '\u{e246}', [3.6, 4.0, 4.4]),
        ]
    } else {
        [
            (1, '\u{e241}', [2.4, 2.8, 3.2]),
            (2, '\u{e243}', [2.8, 3.2, 3.6]),
            (3, '\u{e245}', [3.2, 3.6, 4.0]),
            (4, '\u{e247}', [3.6, 4.0, 4.4]),
        ]
    };
    specifications
        .into_iter()
        .map(|(count, character, heights)| {
            let source = glyph(character);
            FlagTemplates {
                count,
                images: heights
                    .into_iter()
                    .map(|height| resized(&source, height * UNIT))
                    .collect(),
            }
        })
        .collect()
}

pub(super) fn heads() -> &'static [(HeadKind, Vec<GrayImage>)] {
    static CACHE: OnceLock<Vec<(HeadKind, Vec<GrayImage>)>> = OnceLock::new();
    CACHE.get_or_init(build_heads)
}

fn build_heads() -> Vec<(HeadKind, Vec<GrayImage>)> {
    [
        (HeadKind::Filled, '\u{e0a4}'),
        (HeadKind::Whole, '\u{e0a2}'),
    ]
    .into_iter()
    .map(|(kind, character)| {
        let source = glyph(character);
        let images = [0.65, 0.75, 0.85, 0.95, 1.05]
            .into_iter()
            .map(|height| {
                let head = resized(&source, height * UNIT);
                let mut padded = GrayImage::new(head.width() + 4, head.height() + 4);
                imageops::overlay(&mut padded, &head, 2, 2);
                padded
            })
            .collect();
        (kind, images)
    })
    .collect()
}

pub(super) fn open_heads() -> &'static [GrayImage] {
    static CACHE: OnceLock<Vec<GrayImage>> = OnceLock::new();
    CACHE.get_or_init(|| {
        let source = glyph('\u{e0a3}');
        [0.65, 0.75, 0.85, 0.95, 1.05]
            .into_iter()
            .map(|height| resized(&source, height * UNIT))
            .collect()
    })
}

pub(super) fn rests() -> &'static [RestTemplates] {
    static CACHE: OnceLock<Vec<RestTemplates>> = OnceLock::new();
    CACHE.get_or_init(build_rests)
}

fn build_rests() -> Vec<RestTemplates> {
    [
        (Duration::Whole, '\u{e4e3}', 3..=5, 1.2),
        (Duration::Half, '\u{e4e4}', 3..=5, 1.5),
        (Duration::Quarter, '\u{e4e5}', 26..=32, 0.5),
        (Duration::Eighth, '\u{e4e6}', 15..=23, 1.0),
        (Duration::Sixteenth, '\u{e4e7}', 23..=35, 0.5),
        (Duration::ThirtySecond, '\u{e4e8}', 31..=43, 0.0),
        (Duration::SixtyFourth, '\u{e4e9}', 40..=55, -0.5),
    ]
    .into_iter()
    .map(|(duration, character, heights, position)| {
        let source = glyph(character);
        let sizes = heights
            .map(|height| {
                let height = height as f32 / 10.0;
                let images = if matches!(duration, Duration::Whole | Duration::Half) {
                    [10, 12, 14, 16]
                        .into_iter()
                        .map(|width| {
                            GrayImage::from_pixel(
                                width,
                                (height * UNIT).round() as u32,
                                Luma([255]),
                            )
                        })
                        .collect()
                } else {
                    vec![resized(&source, height * UNIT)]
                };
                (height, images)
            })
            .collect();
        RestTemplates {
            duration,
            position,
            sizes,
        }
    })
    .collect()
}
