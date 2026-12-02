//! Streaming normalized correlation with the dense matcher's exact score bits.
use super::window_energy::SquaredIntegral;
use image::GrayImage;

pub(super) struct CorrelationSearch<'a> {
    source: &'a GrayImage,
    energy: SquaredIntegral<'a>,
}

impl<'a> CorrelationSearch<'a> {
    pub(super) fn new(source: &'a GrayImage) -> Self {
        Self {
            source,
            energy: SquaredIntegral::new(source),
        }
    }

    pub(super) fn for_each(&self, template: &GrayImage, mut visit: impl FnMut(u32, u32, f32)) {
        let width = template.width();
        let height = template.height();
        if width > self.source.width() || height > self.source.height() {
            return;
        }
        let stride = self.source.width() as usize;
        let pixels = self.source.as_raw();
        let squared_sum: f32 = template.iter().map(|&v| f32::from(v) * f32::from(v)).sum();
        let ink: Vec<_> = template
            .enumerate_pixels()
            .filter(|(_, _, value)| value[0] != 0)
            .map(|(x, y, value)| (y as usize * stride + x as usize, f32::from(value[0])))
            .collect();
        for y in 0..=self.source.height() - height {
            for x in 0..=self.source.width() - width {
                let energy = self.energy.window(x, y, width, height);
                let source_squared_sum = energy.ordered_sum();
                let offset = y as usize * stride + x as usize;
                let mut dot = 0.0;
                // Zero terms add nothing; all other products retain row order.
                for &(delta, value) in &ink {
                    dot += f32::from(pixels[offset + delta]) * value;
                }
                let norm = (source_squared_sum * squared_sum).sqrt();
                let quality = if norm > 0.0 { dot / norm } else { dot };
                // Include zero scores: the caller may accept a zero-quality
                // first candidate or use it when all stronger bounds fail.
                visit(x, y, quality);
            }
        }
    }
}

#[cfg(test)]
mod tests;
