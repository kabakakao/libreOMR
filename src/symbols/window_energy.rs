//! Constant-time window energies when the original f32 sum is provably exact.
use image::GrayImage;

pub(super) struct SquaredIntegral<'a> {
    source: &'a GrayImage,
    stride: usize,
    sums: Vec<u64>,
}

pub(super) struct Window<'a> {
    source: &'a GrayImage,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    exact: u64,
}

impl<'a> SquaredIntegral<'a> {
    pub(super) fn new(source: &'a GrayImage) -> Self {
        let stride = source.width() as usize + 1;
        let mut sums = vec![0; stride * (source.height() as usize + 1)];
        for (y, pixels) in source.rows().enumerate() {
            let mut row = 0;
            for (x, pixel) in pixels.enumerate() {
                let value = u64::from(pixel[0]);
                row += value * value;
                sums[(y + 1) * stride + x + 1] = sums[y * stride + x + 1] + row;
            }
        }
        Self {
            source,
            stride,
            sums,
        }
    }

    pub(super) fn window(&self, x: u32, y: u32, width: u32, height: u32) -> Window<'a> {
        let a = y as usize * self.stride + x as usize;
        let b = (y + height) as usize * self.stride + x as usize;
        let exact = self.sums[b + width as usize]
            - self.sums[b]
            - (self.sums[a + width as usize] - self.sums[a]);
        Window {
            source: self.source,
            x,
            y,
            width,
            height,
            exact,
        }
    }
}

impl Window<'_> {
    pub(super) fn is_empty(&self) -> bool {
        self.exact == 0
    }

    pub(super) fn ordered_sum(&self) -> f32 {
        // Every u8 square is an exactly representable integer. Up to 2^24,
        // every nonnegative partial sum is exact in f32 as well. Above that
        // bound, converting an integer total could differ from the original
        // row-ordered rounding, so retain the original arithmetic there.
        if self.exact <= 1 << 24 {
            return self.exact as f32;
        }
        let source = self.source.as_raw();
        let stride = self.source.width() as usize;
        let mut sum = 0.0;
        for dy in 0..self.height as usize {
            let row = (self.y as usize + dy) * stride + self.x as usize;
            for &value in &source[row..row + self.width as usize] {
                let value = f32::from(value);
                sum += value * value;
            }
        }
        sum
    }
}

#[cfg(test)]
mod tests;
