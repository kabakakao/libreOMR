//! Generate a reproducible 16-staff recognition fixture with 384 quarter notes.
use image::{GrayImage, imageops};
use libreomr::recognition;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = std::env::args_os()
        .nth(1)
        .ok_or("Usage: dense_note_fixture OUTPUT.png")?;
    let mut image = recognition::demo_image();
    let black = *image.get_pixel(60, 100);
    let white = *image.get_pixel(0, 0);
    // Keep the demo's printed headers and replace its widely spaced notes.
    for y in 0..image.height() {
        for x in 220..image.width() {
            image.put_pixel(x, y, white);
        }
    }
    for top in [100_i32, 280] {
        for line in 0..5 {
            for x in 220..940 {
                image.put_pixel(x, (top + line * 16) as u32, black);
            }
        }
        for index in 0..24 {
            let x = 240 + index * 27;
            let offset = [0, 1, 2, 4, 3, 5, 7, 8][index as usize % 8];
            let y = top + 64 - offset * 8;
            for dy in -6..=6 {
                for dx in -10..=10 {
                    if dx * dx * 36 + dy * dy * 100 <= 3600 {
                        image.put_pixel((x + dx) as u32, (y + dy) as u32, black);
                    }
                }
            }
            for stem_y in y - 42..y {
                image.put_pixel((x + 9) as u32, stem_y as u32, black);
            }
        }
    }
    let mut page = GrayImage::from_pixel(1000, 460 * 8, white);
    for index in 0..8 {
        imageops::replace(&mut page, &image, 0, index * 460);
    }
    page.save(output)?;
    Ok(())
}
