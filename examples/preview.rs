//! Draws every frame of every built-in pet into one picture:
//! `cargo run --example preview` writes `docs/pets.png`.

use ledge_pets::{
    pet::{Anim, Pet},
    render::{draw, HEADROOM},
    BUILTIN,
};
use std::{fs::File, io::BufWriter};

const SCALE: usize = 4;
const CELL: usize = 20 * SCALE;
const BACKGROUND: u32 = 0xff2b2d42;

fn main() {
    let rows: Vec<Vec<_>> = BUILTIN
        .iter()
        .map(|(id, text)| {
            let pet = Pet::parse(id, text).unwrap_or_else(|e| panic!("pets/{id}.pet: {e}"));
            [Anim::Idle, Anim::Walk, Anim::Sleep, Anim::Held]
                .iter()
                .flat_map(|&anim| pet.frames(anim))
                .map(|frame| draw(&pet, frame, false, false, SCALE))
                .collect()
        })
        .collect();

    let cell_w = rows
        .iter()
        .flatten()
        .map(|i| i.width)
        .max()
        .unwrap()
        .max(CELL)
        + SCALE * 2;
    let cell_h = rows.iter().flatten().map(|i| i.height).max().unwrap() - (HEADROOM - 3) * SCALE;
    let width = cell_w * rows.iter().map(Vec::len).max().unwrap();
    let height = cell_h * rows.len() + SCALE * 3;
    let mut sheet = vec![BACKGROUND; width * height];

    for (row, images) in rows.iter().enumerate() {
        for (column, image) in images.iter().enumerate() {
            let left = column * cell_w + (cell_w - image.width) / 2;
            let bottom = (row + 1) * cell_h;
            let skip = HEADROOM * SCALE;
            for y in skip..image.height {
                for x in 0..image.width {
                    let color = image.pixels[y * image.width + x];
                    if color != 0 {
                        sheet[(bottom + y - image.height) * width + left + x] = color;
                    }
                }
            }
        }
    }

    let bytes: Vec<u8> = sheet
        .iter()
        .flat_map(|c| [(c >> 16) as u8, (c >> 8) as u8, *c as u8])
        .collect();
    let file = BufWriter::new(File::create("docs/pets.png").unwrap());
    let mut encoder = png::Encoder::new(file, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&bytes)
        .unwrap();
    println!("Wrote docs/pets.png with {} pets", rows.len());
}
