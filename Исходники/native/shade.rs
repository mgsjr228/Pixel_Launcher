use crate::{
    config::TILES,
    layout::{arrange, Tile as GridTile},
    paint::*,
    platform::*,
    view::Act::*,
    view::*,
};

// Position in cells. A running transition can be redirected by a new drag
// without jumping back to the previous grid location.
#[derive(Clone, Copy)]
struct Slide {
    from: [f32; 4],
    to: [f32; 4],
    at: i64,
}
impl Slide {
    fn sample(self, now: i64) -> [f32; 4] {
        let t = ((now - self.at) as f32 / 178.).clamp(0., 1.);
        let k = 1. - (1. - t).powi(3);
        let mut p = std::array::from_fn(|i| self.from[i] + (self.to[i] - self.from[i]) * k);
        if (self.from[0] - self.to[0]).abs() > 1.9
            && (self.from[1] - self.to[1]).abs() >= 0.98
            && t < 1.
        {
            // Wrap at a row break instead of crossing the whole row.
            let side = (self.from[0] - self.to[0]).signum();
            let part = if t < 0.45 { t / 0.45 } else { (1. - t) / 0.55 };
            let s = 1. - 0.86 * part * part;
            let anchor = if t < 0.45 { self.from } else { self.to };
            p[0] = anchor[0]
                + anchor[2] * (1. - s) * 0.5
                + side * part * if t < 0.45 { 0.30 } else { -0.30 };
            p[1] = anchor[1] + anchor[3] * (1. - s) * 0.5;
            p[2] *= s;
            p[3] *= s;
        }
        p
    }
}
#[derive(Default)]
pub struct TileFlow {
    tracks: std::collections::HashMap<usize, Slide>,
    pub held: Option<(usize, f32, f32)>,
    pub active: bool,
    pub animate: bool,
    paper: Option<(i32, i32, u32, u32, u32, i32, bool, Canvas)>,
}
impl TileFlow {
    fn place(&mut self, id: usize, idx: usize, mut to: [f32; 4], now: i64) -> [f32; 4] {
        let mut instant = !self.animate;
        if let Some((_, w, h)) = self.held.filter(|s| s.0 == idx) {
            to[0] = to[0].min(4. - w);
            to[2] = w;
            to[3] = h;
            instant = true;
        }
        let track = self.tracks.entry(id).or_insert(Slide {
            from: to,
            to,
            at: now,
        });
        if instant {
            *track = Slide {
                from: to,
                to,
                at: now,
            };
            return to;
        }
        if track.to != to {
            *track = Slide {
                from: track.sample(now),
                to,
                at: now,
            };
        }
        if now - track.at >= 178 || track.from == to {
            return to;
        }
        self.active = true;
        track.sample(now)
    }
}
#[cfg(test)]
mod editor_test {
    use super::*;
    #[test]
    fn interrupted_resize() {
        let mut a = TileFlow {
            animate: true,
            ..Default::default()
        };
        let old = [0., 1., 1., 1.];
        let large = [0., 1., 4., 2.];
        assert_eq!(a.place(1, 0, old, 0), old);
        assert_eq!(a.place(1, 0, large, 10), old);
        let v = a.place(1, 0, large, 60);
        assert!(v[2] > 1. && v[2] < 4.);
        assert_eq!(a.place(1, 0, old, 60), v);
        assert_eq!(a.place(1, 0, old, 260), old);
        a.animate = false;
        assert_eq!(a.place(1, 0, large, 261), large);
    }
}

impl Ui {
    pub fn shade_dims(&self) -> (i32, i32, i32, f32) {
        let p = &self.cfg;
        let a = self.area();
        let z = self.zoom();
        let k = (z * p.p("Width") as f32 / 360.).min((a.w() - 2) as f32 / 396.);
        let y = self.top()
            + sc(p.p("Top"), self.dpi).min((a.b - self.top() - sc(375, self.dpi)).max(0));
        let h = ((sc(p.p("Height"), z).min(a.b - y - 2 - sc(20, k))) as f32 / k)
            .round()
            .max(1.) as i32;
        let margin = sc(p.p("Inset"), self.dpi).min((a.w() - sc(396, k) - 1).max(0));
        let x = if p.on("Side") {
            a.r - sc(396, k) - margin
        } else {
            a.l + margin
        };
        (x, y, h, k)
    }
    pub fn positions(&self) -> Vec<i32> {
        let a = self
            .cfg
            .tiles()
            .into_iter()
            .map(|(_, t)| t)
            .collect::<Vec<_>>();
        arrange(&a, self.slots, -1, GridTile { w: 1, h: 1, at: 0 }).unwrap_or_default()
    }
    pub fn edit_dims(&self) -> (f32, i32, i32, i32) {
        let (_, _, h, _) = self.shade_dims();
        let k = (h as f32 / 443.).min(1.);
        let logical = (h as f32 / k).round() as i32;
        let grid = (logical - 235).max(174);
        (
            k,
            logical,
            grid,
            ((grid + 6) as f32 / (((grid + 6) as f32 / 58.).round().max(3.))).round() as i32,
        )
    }
    pub fn shade(&mut self) -> Frame {
        let (x, y, h, k) = self.shade_dims();
        let mut f = Frame::new(x, y, 396, h + 20, k);
        let p = &self.cfg;
        let t = Palette::new(p);
        let r = p.p("Corner");

        let wash = alpha(
            mix(
                t.dock,
                p.accent,
                if p.p("Theme") == 0 { 0.075 } else { 0.025 },
            ),
            (t.dock >> 24) as i32,
        );
        let background = |c: &Canvas| {
            if t.shadow {
                c.shadow(18, 1, 360, h, r);
            }
            c.sheet(18, 1, 360, h, sc(r, 0.66), r, t.dock, wash);
        };
        if self.editing {
            let flow = &mut self.tile_flow;
            if flow.paper.as_ref().is_none_or(|v| {
                (v.0, v.1, v.2, v.3, v.4, v.5, v.6)
                    != (f.c.w, f.c.h, k.to_bits(), t.dock, wash, r, t.shadow)
            }) {
                let paper = Canvas::new(396, h + 20, k);
                background(&paper);
                flow.paper = Some((f.c.w, f.c.h, k.to_bits(), t.dock, wash, r, t.shadow, paper));
            }
            f.c.copy_pixels(&flow.paper.as_ref().unwrap().7);
            self.editor(&mut f, t);
            return f;
        }
        background(&f.c);
        let media = p.p("Media") == 1 || p.p("Media") == 0 && self.media.is_some();
        let min = 321 + 47 * (p.p("Level") + p.p("Sound")) + 150 * media as i32;
        let z = (h as f32 / min as f32).clamp(0.67, 1.);
        let room = (h as f32 / z).round() as i32 - 58;
        let compact = room < 540;
        let mut cy = if compact { 74 } else { 102 };
        let dh = if compact { 47 } else { 52 };
        let gy = cy + dh * (p.p("Level") + p.p("Sound")) + if compact { 5 } else { 10 };
        let rows = ((room - gy - 44 - 150 * media as i32) / 68).clamp(2, 7);
        if self.slots != rows * 4 {
            self.page = self.page * self.slots as usize / (rows * 4) as usize;
            self.slots = rows * 4;
        }
        let end = gy + rows * 68;
        f.scroll = (end + 44 + 150 * media as i32 - room).max(0);
        self.scroll[SHADE] = self.scroll[SHADE].min(f.scroll);
        let left = 18 + (360 - sc(360, z)) / 2;
        let top = 1 - sc(self.scroll[SHADE], z);
        let state = f.c.save();
        f.c.clip(18, 1, 360, sc(room, z));
        f.c.shift(left, top, z);
        let hit = |f: &mut Frame, x: i32, y: i32, w: i32, h: i32, a: Act| {
            f.hit(left + sc(x, z), top + sc(y, z), sc(w, z), sc(h, z), a);
        };
        f.clip = Some(Rect {
            l: 18,
            t: 1,
            r: 378,
            b: 1 + sc(room, z),
        });
        let d = date();
        let ty = if compact { 46 } else { 64 };
        f.c.text(
            &d.clock(p.on("Twelve")),
            17,
            if compact { 8 } else { 13 },
            220,
            if compact { 36 } else { 46 },
            if compact { 27 } else { 34 },
            t.text,
            1,
            0,
        );
        f.c.text(&d.day(), 18, ty, 220, 18, 13, t.faint, 1, 0);
        f.c.glyph(
            if self.online { 0xe839 } else { 0xe774 },
            253,
            ty + 9,
            14,
            t.text,
        );
        f.c.text(&power(), 269, ty, 79, 18, 12, t.text, 1, 0);
        for light in [true, false] {
            if !p.on(if light { "Level" } else { "Sound" }) {
                continue;
            }
            let val = if light { self.light } else { self.vol };
            let a = Act::Slider(light);
            f.c.card(14, cy + 2, 332, 37, 11, t.tile);
            let x = 4 + sc(val, 3.24);
            if val >= 0 {
                f.c.card(14, cy + 2, (x - 5).max(0), 37, 11, t.ac);
                if x > 16 {
                    f.c.card(14 + x - 14, cy + 2, 9, 37, 2, t.ac);
                }
                f.c.card(12 + x, cy, 4, 41, 2, t.ac);
                hit(&mut f, 14, cy, 332, 41, a.clone());
                if self.pressed == a {
                    f.c.text(
                        &format!("{val} %"),
                        14 + if val <= 26 { x + 16 } else { 15 },
                        cy,
                        85,
                        41,
                        13,
                        if val <= 26 { t.faint } else { t.ink },
                        1,
                        0,
                    );
                }
            } else {
                f.c.text(
                    if light {
                        "Яркость недоступна"
                    } else {
                        "Громкость недоступна"
                    },
                    29,
                    cy,
                    230,
                    41,
                    13,
                    t.faint,
                    0,
                    0,
                );
            }
            let gx = 14 + if val < 78 { 308 } else { x - 27 };
            f.c.glyph(
                if light {
                    0xe706
                } else if self.mute || val == 0 {
                    0xe74f
                } else {
                    0xe767
                },
                gx,
                cy + 21,
                18,
                if val < 78 { t.text } else { t.ink },
            );
            if !light && val >= 0 {
                hit(&mut f, gx - 10, cy + 7, 22, 27, Mute);
            }
            cy += dh;
        }
        let pos = self.positions();
        let slots = self.slots;
        let pages = 1 + pos.iter().max().copied().unwrap_or(0) / slots;
        self.page = self.page.min(pages as usize - 1);
        for (i, (id, tile)) in p.tiles().iter().enumerate() {
            let Some(&cell) = pos.get(i) else {
                continue;
            };
            if cell / slots != self.page as i32 {
                continue;
            }
            let (n, code, _, _) = TILES[*id];
            let (x, y) = (14 + cell % 4 * 85, gy + cell % slots / 4 * 68);
            let (w, h) = (tile.w * 85 - 8, tile.h * 68 - 8);
            let active = *id == 4 && p.p("Theme") != 2;
            let badge = *id == 0 && self.online || *id == 1 && self.bt;
            let wide = tile.w > 1;
            let fg = if active { t.ink } else { t.text };
            let base = if active || badge && !wide {
                t.ac
            } else {
                t.tile
            };
            let color = if self.pressed == Act::Tile(*id) {
                mix(base, fg, 0.16)
            } else if self.hover == Act::Tile(*id) {
                mix(base, fg, 0.07)
            } else {
                base
            };
            f.c.card(
                x,
                y,
                w,
                h,
                sc(r, 1.2).min(if active || badge { 20 } else { 30 }),
                color,
            );
            let cx = x + if wide { 30 } else { w / 2 };
            let mid = y + h / 2;
            if badge || *id == 3 {
                f.c.card(
                    cx - 24,
                    mid - 24,
                    48,
                    48,
                    if badge { 16 } else { 24 },
                    if badge { t.ac } else { mix(t.bg, t.ac, 0.21) },
                );
            }
            f.c.glyph(
                if *id == 0 {
                    if self.online {
                        0xe839
                    } else {
                        0xe774
                    }
                } else {
                    code
                },
                cx,
                mid,
                if wide { 21 } else { 24 },
                if badge { t.ink } else { fg },
            );
            if wide {
                f.c.text(
                    n,
                    x + 59,
                    mid - if *id == 0 { 20 } else { 10 },
                    w - 62,
                    20,
                    13,
                    fg,
                    1,
                    0,
                );
                if *id == 0 {
                    f.c.text(
                        if self.online {
                            "Сеть активна"
                        } else {
                            "Нет сети"
                        },
                        x + 59,
                        mid,
                        w - 62,
                        17,
                        11,
                        t.faint,
                        0,
                        0,
                    );
                }
            }
            hit(&mut f, x, y, w, h, Act::Tile(*id));
        }
        f.c.text("Pixel Launcher", 16, end + 8, 101, 23, 12, t.faint, 1, 0);
        let mut dx = 180 - (64 + pages.min(5) * 12 + 8) / 2;
        f.c.glyph(0xe76b, dx + 16, end + 20, 12, t.text);
        hit(&mut f, dx, end + 4, 32, 32, Page(-1));
        dx += 32;
        let first = (self.page as i32 - 2).min(pages - 5).max(0);
        for j in first..(first + 5).min(pages) {
            let active = self.page as i32 == j;
            let w = if active { 14 } else { 6 };
            f.c.card(
                dx + 3,
                end + 17,
                w,
                6,
                3,
                if active { t.text } else { t.dim },
            );
            hit(&mut f, dx, end + 4, w + 6, 32, Page(j - self.page as i32));
            dx += w + 6;
        }
        f.c.glyph(0xe76c, dx + 16, end + 20, 12, t.text);
        hit(&mut f, dx, end + 4, 32, 32, Page(1));
        f.c.glyph(0xe70f, 327, end + 19, 17, t.text);
        hit(&mut f, 308, end, 38, 38, Edit);
        if media {
            self.player(&mut f.c, end + 48);
            for (dx, w, n) in [(22, 44, 1), (284, 51, 2), (300, 44, 3), (71, 217, 1000)] {
                hit(
                    &mut f,
                    dx,
                    end + 48 + if n == 2 { 16 } else { 77 },
                    w,
                    if n == 2 { 52 } else { 39 },
                    Play(n),
                );
            }
        }
        f.c.restore(state);
        f.clip = Option::None;
        let fy = 1 + h - sc(49, z);
        let size = sc(37, z);
        if f.scroll > 0 {
            f.sym(
                32,
                fy,
                size,
                t.tile,
                t.text,
                if self.scroll[SHADE] >= f.scroll {
                    0xe70e
                } else {
                    0xe70d
                },
                sc(15, z),
                ScrollMore,
            );
        }
        f.sym(
            378 - sc(95, z),
            fy,
            size,
            t.tile,
            t.text,
            0xe713,
            sc(18, z),
            Options,
        );
        f.sym(
            378 - sc(51, z),
            fy,
            size,
            t.ac,
            t.ink,
            0xe7e8,
            sc(18, z),
            Power,
        );
        f
    }
    fn player(&self, c: &mut Canvas, y: i32) {
        let m = self.media.as_ref();
        let playing = m.is_some_and(|m| m.playing);
        let base = self.artcolor;
        let fg = 0xff502c25;
        c.card(14, y, 332, 140, 24, base);
        if let Some(art) = &self.art {
            c.image(art, 28, y + 14, 58, 58);
        } else {
            c.card(28, y + 14, 58, 58, 17, 0xfff3a477);
            c.glyph(0xe8d6, 57, y + 43, 28, fg);
        }
        c.text(
            m.map_or("Нет воспроизведения", |m| {
                m.title.as_str()
            }),
            99,
            y + 21,
            174,
            22,
            15,
            fg,
            1,
            0,
        );
        c.text(
            m.map_or("Запустите музыку или видео", |m| {
                m.artist.as_str()
            }),
            99,
            y + 44,
            174,
            18,
            12,
            0xff74493c,
            0,
            0,
        );
        c.card(283, y + 19, 48, 48, 24, fg);
        c.glyph(if playing { 0xe769 } else { 0xe768 }, 307, y + 43, 20, base);
        c.glyph(0xe892, 41, y + 97, 19, fg);
        c.glyph(0xe893, 319, y + 97, 19, fg);
        let total = m.map_or(0, |m| m.end);
        let pos = m
            .map_or(0, |m| m.pos + if playing { time() - m.stamp } else { 0 })
            .clamp(0, total.max(0));
        let x = 71. + 216. * pos as f32 / total.max(1) as f32;
        let cy = (y + 97) as f32;
        let wave =
            |u: f32| cy + (u * 0.21 - (time() % 120000) as f32 * 0.006).sin() * 3.8 * self.wave;
        c.line(x + 5., cy, 287., cy, 3., mix(fg, base, 0.65));
        for i in 72..x as i32 {
            c.line(
                (i - 1) as f32,
                wave((i - 1) as f32),
                i as f32,
                wave(i as f32),
                3.,
                fg,
            );
        }
        c.line(x, cy - 8., x, cy + 8., 3., fg);
        let stamp = |ms: i64| {
            if total < 1 {
                "–:––".into()
            } else {
                format!("{}:{:02}", ms / 60000, ms / 1000 % 60)
            }
        };
        c.text(&stamp(pos), 71, y + 110, 66, 17, 11, fg, 1, 0);
        c.text(&stamp(total), 222, y + 110, 66, 17, 11, fg, 1, 2);
    }
    fn editor(&mut self, f: &mut Frame, t: Palette) {
        let (k, h, grid, cell) = self.edit_dims();
        let x = 18 + (360 - sc(360, k)) / 2;
        let hit = |f: &mut Frame, l: i32, y: i32, w: i32, h: i32, a: Act| {
            f.hit(x + sc(l, k), 1 + sc(y, k), sc(w, k), sc(h, k), a);
        };
        f.c.shift(x, 1, k);
        f.c.text("Плитки", 17, 12, 144, 36, 17, t.text, 1, 0);
        for (x, icon, a) in [(168, 0xe7a7, Undo), (207, 0xe72c, ResetTiles)] {
            f.c.glyph(icon, x + 17, 30, 16, t.faint);
            hit(f, x, 13, 35, 35, a);
        }
        f.c.card(250, 13, 93, 35, 18, t.ac);
        f.c.text("Готово", 250, 13, 93, 35, 13, t.ink, 1, 1);
        hit(f, 250, 13, 93, 35, Save);
        f.c.text(
            "Тяните плитку, правый или нижний край",
            17,
            51,
            329,
            24,
            13,
            t.faint,
            0,
            0,
        );
        let tiles = self.cfg.tiles();
        let pos = self.positions();
        self.chosen = self.chosen.min(tiles.len() - 1);
        let last = tiles
            .iter()
            .zip(&pos)
            .map(|((_, t), a)| a / 4 + t.h)
            .max()
            .unwrap_or(1);
        f.scroll = (last * cell - grid).max(0);
        self.scroll[SHADE] = self.scroll[SHADE].min(f.scroll);
        f.c.card(6, 76, 348, grid + 16, 25, t.ac);
        f.c.card(8, 78, 344, grid + 12, 23, mix(t.bg, t.ac, 0.115));
        let state = f.c.save();
        f.c.clip(12, 84, 336, grid);
        f.clip = Some(Rect {
            l: 0,
            t: 1 + sc(84, k),
            r: 396,
            b: 1 + sc(84 + grid, k),
        });
        self.tile_flow.active = false;
        let now = time();
        self.tile_flow
            .tracks
            .retain(|id, _| tiles.iter().any(|v| v.0 == *id));
        let mut order: Vec<_> = (0..tiles.len()).collect();
        order.sort_by_key(|&i| i == self.chosen);
        for i in order {
            let (id, tile) = tiles[i];
            let at = pos[i];
            let [fx, fy, fw, fh] = self.tile_flow.place(
                id,
                i,
                [
                    (at % 4) as f32,
                    (at / 4) as f32,
                    tile.w as f32,
                    tile.h as f32,
                ],
                now,
            );
            let x = 15 + (fx * 84.).round() as i32;
            let y = 85 + (fy * cell as f32).round() as i32 - self.scroll[SHADE];
            let w = ((fw * 84.).round() as i32 - 8).max(3);
            let h = ((fh * cell as f32).round() as i32 - 8).max(3);
            if y + h < 84 || y >= 84 + grid {
                continue;
            }
            let a = self.chosen == i;
            let fill = if self.hover == Drag(i, false) {
                mix(t.tile, t.ac, 0.13)
            } else {
                t.tile
            };
            let radius = (h / 2).min(33);
            if a {
                f.c.card(x, y, w, h, radius, t.ac);
                f.c.card(x + 2, y + 2, w - 4, h - 4, radius - 2, fill);
            } else {
                f.c.card(x, y, w, h, radius, fill);
            }
            let center = y + h / 2;
            let reveal = ((w as f32 - 76.) / 56.).clamp(0., 1.);
            let cx = x + ((w as f32 / 2.) * (1. - reveal) + 30. * reveal).round() as i32;
            let size = (w.min(h) - 10).clamp(3, 45);
            if reveal > 0. {
                f.c.card(
                    cx - size / 2,
                    center - size / 2,
                    size,
                    size,
                    size / 2,
                    mix(fill, t.ac, reveal * 0.20),
                );
            }
            if w > 17 && h > 17 {
                f.c.glyph(TILES[id].1, cx, center, 21.min(size), t.text);
            }
            if w > 101 {
                f.c.text(
                    TILES[id].0,
                    x + 57,
                    y,
                    w - 67,
                    h,
                    13,
                    mix(fill, t.text, reveal),
                    1,
                    0,
                );
            }
            hit(f, x, y, w, h, Drag(i, false));
            if a {
                // Right for width, bottom for height, corner for both.
                f.c.card(x + w - 5, center - 7, 7, 15, 4, t.ac);
                f.c.card(x + w / 2 - 8, y + h - 4, 16, 6, 3, t.ac);
                hit(f, x + w - 14, center - 16, 18, 32, Drag(i, true));
                hit(f, x + w / 2 - 16, y + h - 13, 32, 16, Drag(i, true));
                hit(f, x + w - 16, y + h - 16, 17, 17, Drag(i, true));
            }
        }
        f.c.restore(state);
        f.clip = Option::None;
        let y = grid + 94;
        f.c.text(
            &format!(
                "{}   {}×{}",
                TILES[tiles[self.chosen].0].0, tiles[self.chosen].1.w, tiles[self.chosen].1.h
            ),
            17,
            y,
            213,
            33,
            13,
            t.ac,
            1,
            0,
        );
        f.c.card(261, y, 82, 32, 16, t.chip);
        f.c.text("Убрать", 261, y, 82, 32, 13, t.text, 1, 1);
        hit(f, 261, y, 82, 32, Remove);
        f.c.text("Добавить плитку", 17, y + 37, 320, 24, 14, t.text, 1, 0);
        let avail = (0..TILES.len())
            .filter(|id| !tiles.iter().any(|a| a.0 == *id))
            .collect::<Vec<_>>();
        let width = 332 / (avail.len() as i32).div_euclid(2).max(2);
        let cols = (avail.len() as i32 + 1) / 2;
        let width = width.min(332 / cols.max(1));
        for (i, id) in avail.into_iter().enumerate() {
            let x = 14 + i as i32 % cols * width;
            let y = y + 65 + i as i32 / cols * 34;
            if y + 32 > h {
                break;
            }
            f.c.card(x, y, width - 4, 31, 15, t.tile);
            f.c.glyph(TILES[id].1, x + 15, y + 16, 14, t.ac);
            if width > 67 {
                f.c.text(TILES[id].0, x + 28, y, width - 34, 31, 11, t.text, 0, 0);
            }
            hit(f, x, y, width - 4, 31, Add(id));
        }
    }
}
