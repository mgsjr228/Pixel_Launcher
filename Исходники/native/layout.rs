//! Deterministic dock and tile layout. Distances are physical screen pixels.
use std::collections::HashSet;
pub extern "system" fn dock(away: i32, using: i32, elapsed: i64) -> i32 {
    if using != 0 {
        1
    } else if away == 0 && elapsed >= 1000 {
        -1
    } else {
        0
    }
}

// -1 = left the edge, -2 = consumed until the cursor leaves.
pub extern "system" fn dwell(since: i64, near: i32, busy: i32, now: i64, delay: i32) -> i64 {
    if near == 0 {
        return -1;
    }
    if busy != 0 || since == -2 {
        return -2;
    }
    let first = if since < 0 { now } else { since };
    if now.saturating_sub(first) >= delay as i64 {
        -2
    } else {
        first
    }
}

// Result: -3 launch, -2 choose, -1 toggle pending request, >=0 minimize,
// -4 restore. Never reverse an action after focus moved to another app.
pub extern "system" fn click(count: i32, active: i32, same_target: i32, elapsed: i64) -> i32 {
    if same_target != 0 && (0..520).contains(&elapsed) {
        -1
    } else if active >= 0 {
        active
    } else {
        match count {
            0 => -3,
            1 => -4,
            _ => -2,
        }
    }
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Tile {
    pub w: i32,
    pub h: i32,
    pub at: i32,
}
impl Tile {
    fn cells(&self, at: i32) -> impl Iterator<Item = i32> + '_ {
        (0..self.h).flat_map(move |y| (0..self.w).map(move |x| at + y * 4 + x))
    }
    fn fits(&self, at: i32, slots: i32, used: &HashSet<i32>) -> bool {
        (0..=4096).contains(&at)
            && at % 4 + self.w <= 4
            && at / slots == (at + 4 * (self.h - 1)) / slots
            && self.cells(at).all(|c| !used.contains(&c))
    }
    fn vacant(&self, start: i32, slots: i32, used: &HashSet<i32>) -> Option<i32> {
        (start..=4096).find(|&at| self.fits(at, slots, used))
    }
}
pub fn arrange(items: &[Tile], slots: i32, pick: i32, target: Tile) -> Option<Vec<i32>> {
    if slots < 8
        || slots % 4 != 0
        || items
            .iter()
            .chain([&target])
            .any(|t| !(1..=4).contains(&t.w) || !(1..=2).contains(&t.h))
    {
        return None;
    }
    let mut used = HashSet::new();
    let mut out = vec![-1; items.len()];
    let mut displaced = 0;
    if pick >= 0 {
        let i = pick as usize;
        displaced = items.get(i)?.at;
        if !target.fits(target.at, slots, &used) {
            return None;
        }
        out[i] = target.at;
        used.extend(target.cells(target.at));
    }
    let mut cursor = 0;
    for (i, tile) in items.iter().enumerate() {
        if out[i] >= 0 {
            continue;
        }
        let mut at = tile.at;
        if at < 0 {
            at = tile.vacant(cursor, slots, &used)?;
            cursor = at + tile.w;
        }
        if tile.fits(at, slots, &used) {
            out[i] = at;
            used.extend(tile.cells(at));
        }
    }
    for (i, tile) in items.iter().enumerate() {
        if out[i] >= 0 {
            continue;
        }
        let at = if tile.fits(displaced, slots, &used) {
            displaced
        } else {
            tile.vacant(0, slots, &used)?
        };
        out[i] = at;
        used.extend(tile.cells(at));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edge_requires_exit() {
        assert_eq!(dwell(-1, 1, 0, 20, 100), 20);
        assert_eq!(dwell(20, 1, 0, 120, 100), -2);
        assert_eq!(dwell(-2, 1, 0, 420, 100), -2);
        assert_eq!(dwell(-2, 0, 0, 500, 100), -1);
    }
    #[test]
    fn toggle() {
        assert_eq!(click(2, 1, 0, 5), 1);
        assert_eq!(click(1, -1, 1, 519), -1);
        assert_eq!(click(1, -1, 1, 520), -4);
        assert_eq!(click(2, -1, 0, 0), -2);
        assert_eq!(click(0, -1, 0, 0), -3);
    }
    #[test]
    fn auto_hide() {
        assert_eq!(dock(0, 0, 999), 0);
        assert_eq!(dock(0, 0, 1000), -1);
        assert_eq!(dock(1, 0, 1200), 0);
        assert_eq!(dock(1, 1, 1250), 1);
    }
    #[test]
    fn preserve_and_swap() {
        let t = Tile { w: 2, h: 1, at: 0 };
        let tiles = [t, Tile { at: 2, ..t }, Tile { at: 4, ..t }];
        assert_eq!(arrange(&tiles, 8, 2, t).unwrap(), [4, 2, 0]);
        assert!(arrange(&tiles, 8, 0, Tile { at: 3, ..t }).is_none());
    }
    #[test]
    fn fill_all_screen_heights() {
        for rows in 2..=7 {
            let tiles: Vec<_> = (0..26)
                .map(|i| Tile {
                    w: i % 4 + 1,
                    h: i % 2 + 1,
                    at: -1,
                })
                .collect();
            let slots = rows * 4;
            let out = arrange(&tiles, slots, -1, tiles[0]).unwrap();
            let mut seen = HashSet::new();
            for (t, at) in tiles.iter().zip(out) {
                assert!(t.fits(at, slots, &seen));
                seen.extend(t.cells(at));
            }
        }
    }
}
