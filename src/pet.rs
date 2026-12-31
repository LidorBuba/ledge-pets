//! Reads `.pet` files. The format is described in `docs/MAKE_A_PET.md`.

use std::collections::HashMap;

pub const MAX_SIZE: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Anim {
    Idle,
    Walk,
    Sleep,
    Fall,
    Held,
    Happy,
}

impl Anim {
    fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "idle" => Self::Idle,
            "walk" => Self::Walk,
            "sleep" => Self::Sleep,
            "fall" => Self::Fall,
            "held" => Self::Held,
            "happy" => Self::Happy,
            _ => return None,
        })
    }

    /// How long each frame stays on screen, in seconds.
    fn frame_time(self) -> f32 {
        match self {
            Self::Idle => 0.6,
            Self::Sleep => 0.9,
            _ => 0.16,
        }
    }
}

/// One picture: `width * height` colors as `0xAARRGGBB`, with 0 for see-through.
pub type Frame = Vec<u32>;

#[derive(Clone, Debug)]
pub struct Pet {
    pub id: String,
    pub name: String,
    pub author: String,
    pub speed: f32,
    pub width: usize,
    pub height: usize,
    anims: HashMap<Anim, Vec<Frame>>,
}

impl Pet {
    pub fn parse(id: &str, text: &str) -> Result<Self, String> {
        let mut pet = Pet {
            id: id.into(),
            name: String::new(),
            author: String::new(),
            speed: 3.0,
            width: 0,
            height: 0,
            anims: HashMap::new(),
        };
        let mut colors: HashMap<char, u32> = HashMap::from([('.', 0)]);
        let mut section: Option<Anim> = None;
        let mut rows: Vec<u32> = Vec::new();
        let mut row_count = 0;

        for (index, raw) in text.trim_start_matches('\u{feff}').lines().enumerate() {
            let line = raw.trim();
            let at = |message: String| format!("line {}: {message}", index + 1);
            if line.is_empty() || line.starts_with("//") {
                continue;
            }

            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                pet.finish_frame(section, &mut rows, &mut row_count)
                    .map_err(at)?;
                let anim = Anim::from_name(name)
                    .ok_or_else(|| at(format!("there is no animation called [{name}]")))?;
                if pet.anims.insert(anim, Vec::new()).is_some() {
                    return Err(at(format!("[{name}] appears twice")));
                }
                section = Some(anim);
            } else if section.is_some() && line == "---" {
                pet.finish_frame(section, &mut rows, &mut row_count)
                    .map_err(at)?;
            } else if section.is_some() {
                let width = line.chars().count();
                if pet.width == 0 {
                    pet.width = width;
                }
                if width != pet.width {
                    return Err(at(format!(
                        "this row is {width} wide, but the first row is {} wide",
                        pet.width
                    )));
                }
                for ch in line.chars() {
                    rows.push(*colors.get(&ch).ok_or_else(|| {
                        at(format!(
                            "'{ch}' has no color; add `{ch} = #rrggbb` near the top"
                        ))
                    })?);
                }
                row_count += 1;
            } else if let Some((key, value)) = line.split_once('=') {
                let mut key = key.trim().chars();
                let (Some(ch), None) = (key.next(), key.next()) else {
                    return Err(at("a color needs a single character before the `=`".into()));
                };
                if ch == '.' {
                    return Err(at("'.' always means see-through".into()));
                }
                let color = parse_color(value.trim())
                    .ok_or_else(|| at("a color looks like `#ff8800`".into()))?;
                colors.insert(ch, color);
            } else if let Some((key, value)) = line.split_once(':') {
                let value = value.trim();
                match key.trim() {
                    "name" => pet.name = value.into(),
                    "author" => pet.author = value.into(),
                    "speed" => {
                        pet.speed = value
                            .parse()
                            .ok()
                            .filter(|speed| (1.0..=10.0).contains(speed))
                            .ok_or_else(|| at("speed must be a number from 1 to 10".into()))?
                    }
                    other => return Err(at(format!("I don't know the setting `{other}`"))),
                }
            } else {
                return Err(at(format!("I don't understand `{line}`")));
            }
        }

        pet.finish_frame(section, &mut rows, &mut row_count)?;
        if pet.name.is_empty() {
            return Err("the pet needs a `name:`".into());
        }
        if !pet.anims.contains_key(&Anim::Idle) {
            return Err("the pet needs an [idle] animation".into());
        }
        if let Some((anim, _)) = pet.anims.iter().find(|(_, frames)| frames.is_empty()) {
            return Err(format!("{anim:?} has no picture"));
        }
        if pet.width > MAX_SIZE || pet.height > MAX_SIZE {
            return Err(format!("pets can be at most {MAX_SIZE}x{MAX_SIZE}"));
        }
        Ok(pet)
    }

    fn finish_frame(
        &mut self,
        section: Option<Anim>,
        rows: &mut Vec<u32>,
        row_count: &mut usize,
    ) -> Result<(), String> {
        let (Some(anim), true) = (section, *row_count > 0) else {
            return Ok(());
        };
        if self.height == 0 {
            self.height = *row_count;
        }
        if *row_count != self.height {
            return Err(format!(
                "the {anim:?} picture above is {row_count} rows tall, but the first picture has {}",
                self.height
            ));
        }
        self.anims
            .get_mut(&anim)
            .unwrap()
            .push(std::mem::take(rows));
        *row_count = 0;
        Ok(())
    }

    /// The pictures for an animation. Anything a pet doesn't have falls back to idle.
    pub fn frames(&self, anim: Anim) -> &[Frame] {
        self.anims
            .get(&anim)
            .unwrap_or_else(|| &self.anims[&Anim::Idle])
    }

    /// Which picture to show after `seconds` of an animation.
    pub fn frame_index(&self, anim: Anim, seconds: f32) -> usize {
        (seconds / anim.frame_time()) as usize % self.frames(anim).len()
    }
}

fn parse_color(text: &str) -> Option<u32> {
    let hex = text.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(0xff00_0000 | u32::from_str_radix(hex, 16).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TINY: &str = "name: Tiny\na = #ff0000\n[idle]\na.\naa\n---\n.a\naa\n";

    #[test]
    fn every_builtin_pet_is_valid() {
        assert!(!crate::BUILTIN.is_empty());
        for (id, text) in crate::BUILTIN {
            let pet = Pet::parse(id, text).unwrap_or_else(|e| panic!("pets/{id}.pet: {e}"));
            assert!(!pet.author.is_empty(), "pets/{id}.pet needs an `author:`");
        }
    }

    #[test]
    fn reads_a_small_pet() {
        let pet = Pet::parse("tiny", TINY).unwrap();
        assert_eq!((pet.width, pet.height), (2, 2));
        assert_eq!(pet.frames(Anim::Idle).len(), 2);
        assert_eq!(
            pet.frames(Anim::Idle)[0],
            [0xffff0000, 0, 0xffff0000, 0xffff0000]
        );
        assert_eq!(pet.frames(Anim::Walk), pet.frames(Anim::Idle));
    }

    #[test]
    fn mistakes_name_the_line() {
        let error = |text: &str| Pet::parse("x", text).unwrap_err();
        assert!(error("name: X\na = #ff0000\n[idle]\naa\na\n").starts_with("line 5:"));
        assert!(error("name: X\na = red\n").starts_with("line 2:"));
        assert!(error("name: X\n[idle]\nq\n").contains("'q' has no color"));
        assert!(error("name: X\n[dance]\n").contains("dance"));
        assert!(error("name: X\n").contains("[idle]"));
        assert!(error("name: X\n[idle]\n[walk]\n.\n").contains("Idle has no picture"));
        assert!(error(&TINY.replace("---\n.a\n", "---\n")).contains("rows tall"));
    }
}
