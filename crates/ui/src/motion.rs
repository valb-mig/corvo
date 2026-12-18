use std::collections::HashMap;
use std::hash::Hash;
use std::mem;
use std::time::{Duration, Instant};

use gpui_kit::{Animation, ease_out_quint};

pub const TIME: Duration = Duration::from_millis(180);

pub fn opening() -> Animation {
    Animation::new(Duration::from_millis(160)).with_easing(ease_out_quint())
}

pub fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    1. - (1. - t).powi(3)
}

fn along(start: Instant, now: Instant) -> f32 {
    ease(now.saturating_duration_since(start).as_secs_f32() / TIME.as_secs_f32())
}

fn done(start: Instant, now: Instant) -> bool {
    now.saturating_duration_since(start) >= TIME
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn mix(a: (f32, f32), b: (f32, f32), t: f32) -> (f32, f32) {
    (lerp(a.0, b.0, t), lerp(a.1, b.1, t))
}

#[derive(Clone, Copy, Debug)]
struct Glide {
    from: (f32, f32),
    alpha: f32,
    to: (f32, f32),
    start: Instant,
}

impl Glide {
    fn at(&self, now: Instant) -> ((f32, f32), f32) {
        let t = along(self.start, now);
        (mix(self.from, self.to, t), lerp(self.alpha, 1., t))
    }
}

pub struct Glides<K> {
    aims: HashMap<K, (f32, f32)>,
    next: HashMap<K, (f32, f32)>,
    glides: HashMap<K, Glide>,
    seen: bool,
}

impl<K> Default for Glides<K> {
    fn default() -> Self {
        Self {
            aims: HashMap::new(),
            next: HashMap::new(),
            glides: HashMap::new(),
            seen: false,
        }
    }
}

impl<K: Eq + Hash + Clone> Glides<K> {
    pub fn place(
        &mut self,
        key: &K,
        to: (f32, f32),
        from: Option<(f32, f32)>,
        now: Instant,
        snap: bool,
    ) -> ((f32, f32), f32) {
        let shows = match self.glides.get(key) {
            Some(glide) => Some(glide.at(now)),
            None => self.aims.get(key).map(|aim| (*aim, 1.)),
        };
        let moved = self.aims.get(key) != Some(&to);
        self.next.insert(key.clone(), to);
        let glide = match shows {
            Some(shows) if !moved => return shows,
            _ if snap || !self.seen => {
                self.glides.remove(key);
                return (to, 1.);
            }
            Some((at, alpha)) => Glide {
                from: at,
                alpha,
                to,
                start: now,
            },
            None => Glide {
                from: from.unwrap_or(to),
                alpha: 0.,
                to,
                start: now,
            },
        };
        self.glides.insert(key.clone(), glide);
        (glide.from, glide.alpha)
    }

    pub fn is_still(&self) -> bool {
        self.seen && self.glides.is_empty()
    }

    pub fn settle(&mut self, now: Instant) -> bool {
        self.aims = mem::take(&mut self.next);
        let aims = &self.aims;
        self.glides
            .retain(|key, glide| aims.contains_key(key) && !done(glide.start, now));
        self.seen = true;
        !self.glides.is_empty()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    pub zoom: f32,
    pub center: (f32, f32),
}

#[derive(Clone, Copy, Debug)]
pub struct Pan {
    from: Sight,
    to: Sight,
    start: Instant,
}

impl Pan {
    pub fn new(from: Sight, to: Sight, start: Instant) -> Self {
        Self { from, to, start }
    }

    pub fn to(&self) -> Sight {
        self.to
    }

    pub fn at(&self, now: Instant) -> Sight {
        if self.done(now) {
            return self.to;
        }
        let t = along(self.start, now);
        Sight {
            zoom: self.from.zoom * (self.to.zoom / self.from.zoom).powf(t),
            center: mix(self.from.center, self.to.center, t),
        }
    }

    pub fn done(&self, now: Instant) -> bool {
        done(self.start, now)
    }
}
