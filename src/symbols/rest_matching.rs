//! Reject impossible rest windows before their expensive normalized correlation.
use image::GrayImage;
use std::ops::Range;

pub(super) struct RestSearch<'a> {
    image: &'a GrayImage,
    stride: usize,
    ink: Vec<u32>,
    energy: super::window_energy::SquaredIntegral<'a>,
}

impl<'a> RestSearch<'a> {
    pub(super) fn new(image: &'a GrayImage) -> Self {
        let stride = image.width() as usize + 1;
        let length = stride * (image.height() as usize + 1);
        let mut ink = vec![0; length];
        for y in 0..image.height() as usize {
            let mut row_ink = 0;
            for x in 0..image.width() as usize {
                let value = image.as_raw()[y * image.width() as usize + x];
                row_ink += u32::from(value > 127);
                let offset = (y + 1) * stride + x + 1;
                ink[offset] = ink[y * stride + x + 1] + row_ink;
            }
        }
        Self {
            image,
            stride,
            ink,
            energy: super::window_energy::SquaredIntegral::new(image),
        }
    }

    fn ink(&self, left: u32, top: u32, right: u32, bottom: u32) -> u32 {
        let a = top as usize * self.stride + left as usize;
        let b = bottom as usize * self.stride + left as usize;
        self.ink[b + (right - left) as usize]
            - self.ink[b]
            - (self.ink[a + (right - left) as usize] - self.ink[a])
    }

    pub(super) fn find(
        &self,
        template: &GrayImage,
        rows: Range<u32>,
        margin: u32,
        maximum_outside: u32,
        minimum: f32,
        accept: impl Fn(u32, u32) -> bool,
    ) -> Vec<(u32, u32, f32)> {
        let width = template.width();
        let height = template.height();
        if width > self.image.width() || height > rows.end.saturating_sub(rows.start) {
            return vec![];
        }
        // Retain row-ordered f32 sums and the original normalization. Skipping
        // zero template coefficients does not change any accepted score or tie.
        let squared_sum: f32 = template.iter().map(|&v| f32::from(v).powi(2)).sum();
        let ink: Vec<_> = template
            .enumerate_pixels()
            .filter(|(_, _, pixel)| pixel[0] != 0)
            .map(|(x, y, pixel)| (x as usize, y as usize, f32::from(pixel[0])))
            .collect();
        let source = self.image.as_raw();
        let source_width = self.image.width() as usize;
        let mut found = Vec::new();
        for y in rows.start..=rows.end - height {
            for x in 0..=self.image.width() - width {
                let energy = self.energy.window(x, y, width, height);
                if energy.is_empty() {
                    continue;
                }
                let outside = self.ink(
                    x.saturating_sub(margin),
                    y.saturating_sub(margin),
                    (x + width + margin).min(self.image.width()),
                    (y + height + margin).min(self.image.height()),
                ) - self.ink(x, y, x + width, y + height);
                if outside > maximum_outside || !accept(x, y) {
                    continue;
                }
                let source_squared_sum = energy.ordered_sum();
                let mut dot = 0.0;
                for &(dx, dy, value) in &ink {
                    dot += f32::from(source[(y as usize + dy) * source_width + x as usize + dx])
                        * value;
                }
                let norm = (source_squared_sum * squared_sum).sqrt();
                let quality = if norm > 0.0 { dot / norm } else { dot };
                if quality.is_finite() && quality >= minimum {
                    found.push((x, y, quality));
                }
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Luma, imageops};
    use imageproc::template_matching::{MatchTemplateMethod, match_template};

    fn reference(
        source: &GrayImage,
        template: &GrayImage,
        rows: Range<u32>,
        margin: u32,
        maximum_outside: u32,
        minimum: f32,
        accept: impl Fn(u32, u32) -> bool,
    ) -> Vec<(u32, u32, f32)> {
        let cropped =
            imageops::crop_imm(source, 0, rows.start, source.width(), rows.end - rows.start)
                .to_image();
        let scores = match_template(
            &cropped,
            template,
            MatchTemplateMethod::CrossCorrelationNormalized,
        );
        scores
            .enumerate_pixels()
            .filter_map(|(x, y, quality)| {
                let y = rows.start + y;
                if !quality[0].is_finite() || quality[0] < minimum || !accept(x, y) {
                    return None;
                }
                let mut outside = 0;
                for row in
                    y.saturating_sub(margin)..(y + template.height() + margin).min(source.height())
                {
                    for column in x.saturating_sub(margin)
                        ..(x + template.width() + margin).min(source.width())
                    {
                        if (column < x
                            || column >= x + template.width()
                            || row < y
                            || row >= y + template.height())
                            && source.get_pixel(column, row)[0] > 127
                        {
                            outside += 1;
                        }
                    }
                }
                (outside <= maximum_outside).then_some((x, y, quality[0]))
            })
            .collect()
    }

    #[test]
    fn filtered_rest_scores_equal_dense_scores_including_gray_pixels_and_clipped_borders() {
        for seed in [0, 17, 83] {
            let mut source = GrayImage::from_fn(51, 65, |x, y| {
                Luma([if (x * 113 + y * 79 + seed) % 13 < 4 {
                    ((x * 7 + y * 17 + seed) % 256) as u8
                } else {
                    0
                }])
            });
            let template = GrayImage::from_fn(9, 15, |x, y| {
                Luma([if x == 4 || (y > 5 && x > 2) {
                    ((x * 13 + y * 17 + seed) % 128 + 128) as u8
                } else {
                    0
                }])
            });
            for (x, y) in [(0, 0), (15, 20), (42, 50)] {
                imageops::replace(&mut source, &template, x, y);
            }
            for rows in [0..65, 3..62, 15..40] {
                for (margin, maximum, minimum) in [(2, 3, 0.78), (4, 7, 0.82), (2, 300, 0.74)] {
                    let accept = |x, y| x % 3 != 1 && y % 4 != 2;
                    let expected = reference(
                        &source,
                        &template,
                        rows.clone(),
                        margin,
                        maximum,
                        minimum,
                        accept,
                    );
                    let actual = RestSearch::new(&source).find(
                        &template,
                        rows.clone(),
                        margin,
                        maximum,
                        minimum,
                        accept,
                    );
                    assert_eq!(actual, expected);
                    if maximum == 300 {
                        assert!(!actual.is_empty());
                    }
                }
            }
        }
    }

    #[test]
    fn empty_windows_and_dark_gray_ink_preserve_threshold_behavior() {
        for value in [0, 1, 127, 128, 255] {
            let source = GrayImage::from_pixel(17, 21, Luma([value]));
            let template = GrayImage::from_pixel(7, 9, Luma([255]));
            for maximum in [3, 1000] {
                assert_eq!(
                    RestSearch::new(&source).find(&template, 0..21, 4, maximum, 0.86, |_, _| true),
                    reference(&source, &template, 0..21, 4, maximum, 0.86, |_, _| true)
                );
            }
        }
    }
}
