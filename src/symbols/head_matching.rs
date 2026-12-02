//! Apply existing head exclusions before scoring, retaining dense score bits.
use super::{GrayImage, HeadKind, HeaderImage, Notehead, Staff, notehead_is_excluded};

#[cfg(test)]
mod tests;

pub(super) struct HeadSearch<'a> {
    prepared: &'a HeaderImage,
    staff: &'a Staff,
    holes: &'a [Notehead],
    energy: super::window_energy::SquaredIntegral<'a>,
}

impl<'a> HeadSearch<'a> {
    pub(super) fn new(prepared: &'a HeaderImage, staff: &'a Staff, holes: &'a [Notehead]) -> Self {
        Self {
            prepared,
            staff,
            holes,
            energy: super::window_energy::SquaredIntegral::new(&prepared.image),
        }
    }

    pub(super) fn find(&self, template: &GrayImage, kind: HeadKind) -> Vec<(f32, Notehead)> {
        let image = self.prepared;
        let width = template.width();
        let height = template.height();
        if width == 0 || height == 0 || width > image.image.width() || height > image.image.height()
        {
            return vec![];
        }
        let stride = image.image.width() as usize;
        let source = image.image.as_raw();
        let minimum = if kind == HeadKind::Filled { 0.82 } else { 0.74 };
        // Same row-ordered f32 sums as imageproc's normalized cross correlation.
        // Dropping zero template terms preserves all dot-product score bits.
        let template_squared_sum: f32 = template.iter().map(|&v| f32::from(v) * f32::from(v)).sum();
        let ink: Vec<_> = template
            .enumerate_pixels()
            .filter(|(_, _, pixel)| pixel[0] != 0)
            .map(|(x, y, pixel)| (y as usize * stride + x as usize, f32::from(pixel[0])))
            .collect();
        let centers_x: Vec<_> = (0..=image.image.width() - width)
            .map(|x| image.left + (x as f32 + width as f32 / 2.0) / image.scale)
            .collect();
        let gap = self.staff.spacing();
        let mut found = Vec::new();
        for y in 0..=image.image.height() - height {
            let center_y = image.top + (y as f32 + height as f32 / 2.0) / image.scale;
            let snapped_y = self.staff.y_at_pitch(self.staff.pitch_at(center_y));
            if (center_y - snapped_y).abs() > gap * 0.22 {
                continue;
            }
            for (x, &center_x) in centers_x.iter().enumerate() {
                // Occupancy includes every grayscale value above zero, not just
                // thresholded black/white ink. Empty windows score exactly zero.
                let energy = self.energy.window(x as u32, y, width, height);
                if energy.is_empty()
                    || notehead_is_excluded(self.staff, center_x, center_y)
                    || (kind == HeadKind::Filled
                        && self.holes.iter().any(|hole| {
                            (hole.x - center_x).abs() < gap * 0.9
                                && (hole.y - center_y).abs() < gap * 0.7
                        }))
                {
                    continue;
                }
                let offset = y as usize * stride + x;
                let source_squared_sum = energy.ordered_sum();
                let mut dot = 0.0;
                for &(delta, value) in &ink {
                    dot += f32::from(source[offset + delta]) * value;
                }
                let norm = (source_squared_sum * template_squared_sum).sqrt();
                let quality = if norm > 0.0 { dot / norm } else { dot };
                if quality.is_finite() && quality >= minimum {
                    found.push((
                        quality,
                        Notehead {
                            x: center_x,
                            y: center_y,
                            kind,
                        },
                    ));
                }
            }
        }
        found
    }
}
