//! One row with fixed end points. Scale changes are paid for by neighbouring
//! slots. Drag reordering uses the unscaled hit grid so the finger's target
//! never moves back and forth as the icons slide into place.
use std::collections::HashMap;

pub fn row(scales: &[f32], pitch: i32) -> Vec<(i32, i32)> {
    if scales.is_empty() {
        return vec![];
    }
    let n = scales.len();
    let width = pitch * n as i32;
    let dims: Vec<_> = scales
        .iter()
        .enumerate()
        .map(|(i, &scale)| {
            let near = |index: usize| scales.get(index).map_or(0., |v| (v - 1.).max(0.));
            let pressure = near(i.wrapping_sub(1)).max(near(i + 1));
            (42. * (scale - pressure * 0.32).clamp(0.90, 1.15)).round() as i32
        })
        .collect();
    let extra = (width - dims.iter().sum::<i32>()) as f32 / n as f32;
    let mut x = 0.;
    let mut left = 0;
    dims.into_iter()
        .enumerate()
        .map(|(i, d)| {
            x += d as f32 + extra;
            let right = if i + 1 == n { width } else { x.round() as i32 };
            let slot = right - left;
            left = right;
            (slot, d.min(slot))
        })
        .collect()
}

#[derive(Clone, Copy)]
struct Move {
    from: f32,
    slot: i32,
    start: i64,
}
fn ease(age: i64) -> f32 {
    1. - (1. - (age as f32 / 165.).clamp(0., 1.)).powi(3)
}
impl Move {
    fn sample(self, now: i64) -> f32 {
        self.from + (self.slot as f32 - self.from) * ease(now - self.start)
    }
}
#[derive(Default)]
pub struct Flow {
    slots: HashMap<String, Move>,
    pub active: bool,
    pub animate: bool,
    pub zoom: Option<(f32, i64)>,
    pub origin: i32,
    pub offset: usize,
}
impl Flow {
    pub fn size(&self, to: i32, now: i64) -> f32 {
        self.zoom.map_or(to as f32, |(from, start)| {
            from + (to as f32 - from) * ease(now - start)
        })
    }
    pub fn begin(&mut self, visible: &[String], offset: usize, origin: i32, now: i64) {
        self.origin = origin;
        if self.offset != offset || !self.animate {
            self.slots.clear();
        }
        self.offset = offset;
        self.slots.retain(|id, _| visible.contains(id));
        if !self.animate || self.zoom.is_some_and(|(_, start)| now - start >= 165) {
            self.zoom = None;
        }
        self.active = self.zoom.is_some();
    }
    pub fn shift(&mut self, id: &str, slot: i32, now: i64) -> i32 {
        let item = self.slots.entry(id.into()).or_insert(Move {
            slot,
            from: slot as f32,
            start: now,
        });
        if item.slot != slot {
            *item = Move {
                from: item.sample(now),
                slot,
                start: now,
            };
        }
        if !self.animate || item.from == slot as f32 || now - item.start >= 165 {
            return 0;
        }
        self.active = true;
        (item.sample(now) - slot as f32).round() as i32
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hover_and_hold_keep_width_and_spacing() {
        for n in 1..=36 {
            for pitch in [48, 54, 70] {
                for hot in 0..n {
                    let mut s = vec![1.; n];
                    s[hot] = 1.15;
                    let r = row(&s, pitch);
                    assert_eq!(r.iter().map(|p| p.0).sum::<i32>(), pitch * n as i32);
                    assert_eq!(r[hot].1, 48);
                    assert!(r.iter().all(|p| p.1 <= p.0 && p.1 >= 37));
                    if hot > 0 {
                        assert!(r[hot - 1].1 < 42);
                    }
                }
            }
        }
    }
    #[test]
    fn reverse_from_current_position() {
        let mut f = Flow {
            animate: true,
            ..Default::default()
        };
        assert_eq!(f.shift("A", 0, 0), 0);
        assert_eq!(f.shift("A", 108, 10), -108);
        let p = 108 + f.shift("A", 108, 76);
        assert!(p > 0 && p < 108);
        assert_eq!(f.shift("A", 0, 76), p);
        assert_eq!(f.shift("A", 0, 300), 0);
    }
}
