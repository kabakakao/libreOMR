//! Prepare page previews without blocking the native window's event loop.
use super::*;

// Avoid uploading hundreds of MiB for a single scan. Source pixels and editing
// coordinates retain their original resolution.
const MAX_PREVIEW_SIDE: usize = 4096;

struct Prepared {
    size: Vec2,
    pixels: egui::ColorImage,
}

#[derive(Default)]
pub(super) struct PageTexture {
    handle: Option<egui::TextureHandle>,
    size: Option<Vec2>,
    pending: Option<(Vec2, mpsc::Receiver<Prepared>)>,
    dirty: bool,
    thumbnail: bool,
}

impl PageTexture {
    pub(super) fn as_ref(&self) -> Option<&egui::TextureHandle> {
        self.handle.as_ref()
    }

    pub(super) fn size(&self) -> Option<Vec2> {
        self.size
    }

    pub(super) fn requested_size(&self) -> Option<Vec2> {
        self.pending.as_ref().map(|(size, _)| *size).or(self.size)
    }

    pub(super) fn is_requested(&self) -> bool {
        !self.dirty && (self.handle.is_some() || self.pending.is_some())
    }

    pub(super) fn is_thumbnail(&self) -> bool {
        self.thumbnail
    }

    pub(super) fn invalidate(&mut self) {
        // Keep the visible texture until its replacement is complete. Dropping
        // the receiver also prevents an obsolete worker result from being used.
        self.pending = None;
        self.dirty = true;
    }

    pub(super) fn request(&mut self, context: &egui::Context, image: GrayImage) {
        let size = Vec2::new(image.width() as f32, image.height() as f32);
        self.request_sized(context, image, size);
    }

    pub(super) fn request_sized(&mut self, context: &egui::Context, image: GrayImage, size: Vec2) {
        self.thumbnail = size != Vec2::new(image.width() as f32, image.height() as f32);
        let limit = context
            .input(|input| input.max_texture_side)
            .clamp(1, MAX_PREVIEW_SIDE);
        let (sender, receiver) = mpsc::channel();
        self.pending = Some((size, receiver));
        self.dirty = false;
        let context = context.clone();
        std::thread::spawn(move || {
            let pixels = Self::prepare(&image, limit);
            if sender.send(Prepared { size, pixels }).is_ok() {
                context.request_repaint();
            }
        });
    }

    pub(super) fn prepare(image: &GrayImage, limit: usize) -> egui::ColorImage {
        let limit = limit.clamp(1, MAX_PREVIEW_SIDE) as u64;
        let longest = u64::from(image.width().max(image.height()));
        let display = if longest > limit {
            let scaled = |side: u32| (u64::from(side) * limit / longest).max(1) as u32;
            std::borrow::Cow::Owned(image::imageops::resize(
                image,
                scaled(image.width()),
                scaled(image.height()),
                image::imageops::FilterType::Triangle,
            ))
        } else {
            std::borrow::Cow::Borrowed(image)
        };
        egui::ColorImage::from_gray(
            [display.width() as usize, display.height() as usize],
            display.as_raw(),
        )
    }

    fn apply(&mut self, context: &egui::Context, prepared: Prepared) {
        if let Some(handle) = &mut self.handle {
            handle.set(prepared.pixels, egui::TextureOptions::LINEAR);
        } else {
            self.handle =
                Some(context.load_texture("score", prepared.pixels, egui::TextureOptions::LINEAR));
        }
        self.size = Some(prepared.size);
        self.pending = None;
    }

    pub(super) fn poll(&mut self, context: &egui::Context) {
        if let Some((_, receiver)) = &self.pending {
            match receiver.try_recv() {
                Ok(prepared) => self.apply(context, prepared),
                Err(mpsc::TryRecvError::Disconnected) => self.pending = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
    }

    #[cfg(test)]
    pub(super) fn finish(&mut self, context: &egui::Context) {
        if let Some((_, receiver)) = &self.pending {
            let prepared = receiver
                .recv_timeout(std::time::Duration::from_secs(10))
                .unwrap();
            self.apply(context, prepared);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_page_texture_keeps_visible_image_and_discards_obsolete_results() {
        let context = egui::Context::default();
        let mut texture = PageTexture::default();
        texture.request(&context, GrayImage::new(30, 40));
        texture.finish(&context);
        let id = texture.as_ref().unwrap().id();
        // Drain the first upload before simulating a worker that is still busy.
        let _ = context.run(Default::default(), |_| {});
        let (sender, receiver) = mpsc::channel();
        texture.pending = Some((Vec2::new(60.0, 80.0), receiver));
        for _ in 0..3 {
            let output = context.run(Default::default(), |context| texture.poll(context));
            assert_eq!(texture.as_ref().unwrap().id(), id);
            assert_eq!(texture.size(), Some(Vec2::new(30.0, 40.0)));
            assert!(
                output
                    .textures_delta
                    .set
                    .iter()
                    .all(|(changed, _)| *changed != id)
            );
        }
        texture.invalidate();
        assert!(
            sender
                .send(Prepared {
                    size: Vec2::new(60.0, 80.0),
                    pixels: PageTexture::prepare(&GrayImage::new(60, 80), 2048),
                })
                .is_err()
        );
        texture.poll(&context);
        assert_eq!(texture.as_ref().unwrap().id(), id);
        assert_eq!(texture.size(), Some(Vec2::new(30.0, 40.0)));
        assert!(!texture.is_requested());
        texture.request(&context, GrayImage::new(100, 200));
        texture.finish(&context);
        assert_eq!(texture.as_ref().unwrap().id(), id);
        assert_eq!(texture.size(), Some(Vec2::new(100.0, 200.0)));
    }
}
