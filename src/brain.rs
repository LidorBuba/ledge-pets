//! Decides what a pet does and moves it around. No Windows code here, so it is easy to test.

use crate::pet::Anim;

const GRAVITY: f32 = 1800.0;
const MAX_THROW: f32 = 1500.0;
/// A floor this many pixels above the feet still counts as being stood on.
const STEP: f32 = 2.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

/// An open window the pet can stand on.
#[derive(Clone, Copy, Debug)]
pub struct Platform {
    pub id: isize,
    pub rect: Rect,
}

pub struct World<'a> {
    /// The usable part of the pet's monitor. Its bottom is the top of the taskbar.
    pub area: Rect,
    /// Open windows, front to back.
    pub platforms: &'a [Platform],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Floor {
    pub y: f32,
    /// The window being stood on, or 0 for the taskbar.
    pub id: isize,
}

impl World<'_> {
    /// The first thing below a point that a pet of this height could stand on.
    pub fn floor_under(&self, x: f32, feet: f32, height: f32) -> Floor {
        let mut floor = Floor {
            y: self.area.bottom,
            id: 0,
        };
        for (i, platform) in self.platforms.iter().enumerate() {
            let r = platform.rect;
            let reachable = x >= r.left && x < r.right && r.top >= feet - STEP && r.top < floor.y;
            let fits = r.top - height >= self.area.top;
            let covered = self.platforms[..i].iter().any(|front| {
                let f = front.rect;
                x >= f.left && x < f.right && r.top >= f.top && r.top < f.bottom
            });
            if reachable && fits && !covered {
                floor = Floor {
                    y: r.top,
                    id: platform.id,
                };
            }
        }
        floor
    }
}

pub struct Body {
    /// The middle of the feet, in screen pixels.
    pub x: f32,
    pub y: f32,
    pub facing_left: bool,
    pub anim: Anim,
    /// Seconds since the current animation began.
    pub clock: f32,
    pub standing_on: isize,
    /// Width and height on screen.
    pub size: (f32, f32),
    /// Pixels per second.
    pub speed: f32,
    velocity: (f32, f32),
    time_left: f32,
    rng: u32,
}

impl Body {
    pub fn new(x: f32, y: f32, seed: u32) -> Self {
        Body {
            x,
            y,
            facing_left: seed.is_multiple_of(2),
            anim: Anim::Fall,
            clock: 0.0,
            standing_on: 0,
            size: (48.0, 48.0),
            speed: 40.0,
            velocity: (0.0, 0.0),
            time_left: 0.0,
            rng: seed | 1,
        }
    }

    pub fn step(&mut self, dt: f32, world: &World) {
        self.clock += dt;
        match self.anim {
            Anim::Held => {}
            Anim::Fall => self.fall(dt, world),
            _ => self.live(dt, world),
        }
    }

    pub fn grab(&mut self) {
        self.set(Anim::Held, 0.0);
        self.standing_on = 0;
    }

    pub fn let_go(&mut self, vx: f32, vy: f32) {
        self.velocity = (
            vx.clamp(-MAX_THROW, MAX_THROW),
            vy.clamp(-MAX_THROW, MAX_THROW),
        );
        self.set(Anim::Fall, 0.0);
    }

    pub fn cuddle(&mut self) {
        self.set(Anim::Happy, 1.5);
    }

    fn fall(&mut self, dt: f32, world: &World) {
        let before = self.y;
        self.velocity.1 += GRAVITY * dt;
        self.x += self.velocity.0 * dt;
        self.y += self.velocity.1 * dt;
        if self.keep_inside(world) {
            self.velocity.0 *= -0.5;
        }
        if self.velocity.1 < 0.0 {
            return;
        }
        let floor = world.floor_under(self.x, before, self.size.1);
        if self.y >= floor.y {
            self.y = floor.y;
            self.standing_on = floor.id;
            self.velocity = (0.0, 0.0);
            self.set(Anim::Idle, 1.0);
        }
    }

    fn live(&mut self, dt: f32, world: &World) {
        let floor = world.floor_under(self.x, self.y, self.size.1);
        if floor.y > self.y + STEP {
            self.let_go(0.0, 0.0);
            return;
        }
        self.y = floor.y;
        self.standing_on = floor.id;

        if self.anim == Anim::Walk {
            let step = self.speed * dt * if self.facing_left { -1.0 } else { 1.0 };
            let ahead = world.floor_under(self.x + step, self.y, self.size.1);
            // At a ledge, usually turn around and sometimes jump.
            if ahead.y > self.y + STEP && self.random() > 0.25 {
                self.facing_left = !self.facing_left;
            } else {
                self.x += step;
                if self.keep_inside(world) {
                    self.facing_left = !self.facing_left;
                }
            }
        }

        self.time_left -= dt;
        if self.time_left <= 0.0 {
            self.choose();
        }
    }

    fn choose(&mut self) {
        let roll = self.random();
        let length = self.random();
        if roll < 0.55 {
            self.facing_left = self.random() < 0.5;
            self.set(Anim::Walk, 2.0 + length * 6.0);
        } else if roll < 0.9 {
            self.set(Anim::Idle, 2.0 + length * 4.0);
        } else {
            self.set(Anim::Sleep, 15.0 + length * 30.0);
        }
    }

    fn set(&mut self, anim: Anim, seconds: f32) {
        if self.anim != anim {
            self.clock = 0.0;
        }
        self.anim = anim;
        self.time_left = seconds;
    }

    /// Returns true if the pet had reached the edge of the monitor.
    fn keep_inside(&mut self, world: &World) -> bool {
        let half = self.size.0 / 2.0;
        let (low, high) = (world.area.left + half, world.area.right - half);
        let hit = self.x < low || self.x > high;
        self.x = self.x.min(high).max(low);
        hit
    }

    /// A number from 0 up to 1 (xorshift).
    fn random(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / (1u32 << 24) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect {
        left: 0.0,
        top: 0.0,
        right: 1000.0,
        bottom: 800.0,
    };
    const DT: f32 = 1.0 / 30.0;

    fn window(id: isize, left: f32, top: f32, right: f32, bottom: f32) -> Platform {
        Platform {
            id,
            rect: Rect {
                left,
                top,
                right,
                bottom,
            },
        }
    }

    fn drop_at(x: f32, platforms: &[Platform]) -> Body {
        let mut body = Body::new(x, 60.0, 7);
        for _ in 0..300 {
            body.step(
                DT,
                &World {
                    area: AREA,
                    platforms,
                },
            );
            if body.anim != Anim::Fall {
                break;
            }
        }
        body
    }

    #[test]
    fn falls_to_the_taskbar_or_a_window() {
        let windows = [window(5, 100.0, 400.0, 500.0, 700.0)];
        let on_window = drop_at(300.0, &windows);
        assert_eq!((on_window.y, on_window.standing_on), (400.0, 5));
        let on_taskbar = drop_at(700.0, &windows);
        assert_eq!((on_taskbar.y, on_taskbar.standing_on), (800.0, 0));
    }

    #[test]
    fn ignores_hidden_edges_and_maximized_windows() {
        let windows = [
            window(1, 0.0, 300.0, 1000.0, 790.0),
            window(2, 0.0, 500.0, 1000.0, 700.0),
        ];
        let world = World {
            area: AREA,
            platforms: &windows,
        };
        assert_eq!(world.floor_under(500.0, 350.0, 48.0).id, 0);
        let maximized = [window(3, 0.0, 0.0, 1000.0, 800.0)];
        let world = World {
            area: AREA,
            platforms: &maximized,
        };
        assert_eq!(world.floor_under(500.0, -10.0, 48.0).id, 0);
    }

    #[test]
    fn falls_when_its_window_closes() {
        let mut body = drop_at(300.0, &[window(5, 100.0, 400.0, 500.0, 700.0)]);
        body.step(
            DT,
            &World {
                area: AREA,
                platforms: &[],
            },
        );
        assert_eq!(body.anim, Anim::Fall);
    }

    #[test]
    fn stays_on_the_monitor_for_an_hour() {
        let windows = [window(5, 100.0, 400.0, 500.0, 700.0)];
        for seed in 1..10 {
            let mut body = Body::new(300.0, 60.0, seed);
            body.let_go(9999.0, -9999.0);
            for _ in 0..30 * 60 * 60 {
                body.step(
                    DT,
                    &World {
                        area: AREA,
                        platforms: &windows,
                    },
                );
                assert!((24.0..=976.0).contains(&body.x) && body.y <= 800.0);
            }
        }
    }
}
