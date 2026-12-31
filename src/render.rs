//! Turns a pet picture into pixels for the screen.

use crate::pet::Pet;

/// Empty rows kept above the pet for the heart.
pub const HEADROOM: usize = 7;

const HEART: [&str; 5] = ["rr.rr", "rrrrr", "rrrrr", ".rrr.", "..r.."];
const HEART_COLOR: u32 = 0xffff4d6d;

pub struct Image {
    pub width: usize,
    pub height: usize,
    /// `0xAARRGGBB`. Pixels are fully solid or fully see-through.
    pub pixels: Vec<u32>,
}

/// Draws one frame, `scale` screen pixels per pet pixel.
pub fn draw(pet: &Pet, frame: &[u32], flip: bool, heart: bool, scale: usize) -> Image {
    let (w, h) = (pet.width, pet.height + HEADROOM);
    let mut small = vec![0u32; w * h];
    for y in 0..pet.height {
        for x in 0..w {
            let from = if flip { w - 1 - x } else { x };
            small[(y + HEADROOM) * w + x] = frame[y * w + from];
        }
    }
    if heart && w >= 5 {
        let left = (w - 5) / 2;
        for (y, row) in HEART.iter().enumerate() {
            for (x, ch) in row.bytes().enumerate() {
                if ch == b'r' {
                    small[y * w + left + x] = HEART_COLOR;
                }
            }
        }
    }

    let (width, height) = (w * scale, h * scale);
    let pixels = (0..width * height)
        .map(|i| small[(i / width / scale) * w + (i % width) / scale])
        .collect();
    Image {
        width,
        height,
        pixels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pet::Anim;

    #[test]
    fn scales_and_flips() {
        let pet = Pet::parse("t", "name: T\na = #0000ff\n[idle]\na..\n").unwrap();
        let frame = &pet.frames(Anim::Idle)[0];
        let image = draw(&pet, frame, false, false, 2);
        assert_eq!((image.width, image.height), (6, (1 + HEADROOM) * 2));
        let last_row = &image.pixels[image.pixels.len() - 6..];
        assert_eq!(last_row, [0xff0000ff, 0xff0000ff, 0, 0, 0, 0]);
        let flipped = draw(&pet, frame, true, false, 1);
        assert_eq!(
            flipped.pixels[flipped.pixels.len() - 3..],
            [0, 0, 0xff0000ff]
        );
    }
}
