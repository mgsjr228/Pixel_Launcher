use crate::{
    data::{self, display, size, Place},
    model::*,
    paint::{mix, Canvas, C},
    win::*,
};
use std::sync::atomic::Ordering::Relaxed;
fn r(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect::new(x, y, w, h)
}
fn card(c: &Canvas, b: Rect, round: i32, color: C) {
    c.card(b.x, b.y, b.w(), b.h(), round, color);
}
fn mid(b: Rect) -> (i32, i32) {
    ((b.x + b.r) / 2, (b.y + b.b) / 2)
}
fn ease(t: u64, d: u64) -> f32 {
    if t == 0 {
        1.
    } else {
        1. - (1. - (now().saturating_sub(t) as f32 / d as f32).min(1.)).powi(3)
    }
}
#[derive(Clone, Copy)]
struct Theme {
    dark: bool,
    bg: C,
    paper: C,
    surface: C,
    raised: C,
    ink: C,
    sub: C,
    line: C,
    selected: C,
    primary: C,
    on: C,
    subtle: C,
    alert: C,
    blue: C,
}
impl Theme {
    fn new(dark: bool, accent: C) -> Self {
        let base = mix(0xff496bbe, accent, 0.88);
        let blue = if dark {
            mix(0xffedf4ff, base, 0.79)
        } else {
            mix(0xff192455, base, 0.37)
        };
        let (bg, paper, ink, sub, line, alert) = if dark {
            (
                mix(0xff0e131c, base, 0.08),
                mix(0xff171d26, base, 0.08),
                0xffeff4ff,
                0xffb4bfcd,
                0xff34414f,
                0xffffb4ad,
            )
        } else {
            (
                mix(0xfffafbff, base, 0.088),
                0xffffffff,
                0xff192131,
                0xff556278,
                0xffe4e9f1,
                0xffb4232f,
            )
        };
        let surface = mix(paper, base, if dark { 0.17 } else { 0.075 });
        Self {
            dark,
            bg,
            paper,
            ink,
            sub,
            line,
            alert,
            blue,
            surface,
            subtle: mix(paper, blue, 0.11),
            raised: if dark { mix(paper, blue, 0.09) } else { paper },
            selected: if dark {
                mix(paper, base, 0.42)
            } else {
                mix(paper, base, 0.21)
            },
            primary: if dark {
                mix(0xffc6deff, base, 0.76)
            } else {
                mix(0xffdfedff, base, 0.52)
            },
            on: 0xff092e59,
        }
    }
    fn tint(self, index: usize) -> (C, C, C) {
        let (bg, front, fg) = [
            (0xffe0eaff, 0xff8ab3fc, 0xff254889),
            (0xffd6f2e9, 0xff77d4ba, 0xff075942),
            (0xfffceccb, 0xffffc967, 0xff7c4b00),
            (0xffede5ff, 0xffc1a4fa, 0xff513180),
            (0xffffe1eb, 0xfff7a3c2, 0xff91294e),
            (0xffd7eef9, 0xff83cceb, 0xff165072),
            (0xffdfeaff, 0xff99bcfc, 0xff1a4c9b),
            (0xffffe6d6, 0xffffb079, 0xff7a3f19),
        ][index % 8];
        (
            if self.dark {
                mix(self.paper, front, 0.18)
            } else {
                bg
            },
            front,
            fg,
        )
    }
}
fn folder(c: &mut Canvas, x: i32, y: i32, w: i32, front: C, ink: C, code: u32) {
    let m = |n: i32| (w * n + 25) / 50;
    c.card(x, y, m(24), m(22), m(6), mix(front, ink, 0.22));
    c.poly(
        &[
            [x as f32 + m(15) as f32, y as f32],
            [(x + m(22)) as f32, y as f32],
            [(x + m(33)) as f32, (y + m(8)) as f32],
            [(x + m(15)) as f32, (y + m(8)) as f32],
        ],
        mix(front, ink, 0.22),
    );
    c.card(x, y + m(6), w, m(32), m(6), mix(front, ink, 0.22));
    c.card(
        x + m(4),
        y + m(10),
        w - m(8),
        m(20),
        m(3),
        mix(front, 0xffffffff, 0.76),
    );
    c.card(x, y + m(13), w, m(26), m(6), front);
    if code != 0 {
        c.glyph(code, x + m(34), y + m(26), m(15).max(10), ink);
    }
}
fn badge(c: &mut Canvas, x: i32, y: i32, d: i32, code: u32, idx: usize, t: Theme) {
    let (bg, fg, ink) = t.tint(idx);
    let color = if t.dark { fg } else { ink };
    c.card(x, y, d, d, d / 3, bg);
    c.glyph(code, x + d / 2, y + d / 2, d / 2, color);
}
fn file_icon(s: &str) -> (u32, usize) {
    match s {
        "jpg" | "jpeg" | "png" | "heic" | "bmp" | "webp" | "svg" | "gif" | "avif" | "raw" => {
            (0xe91b, 3)
        }
        "mp4" | "avi" | "mkv" | "mov" | "webm" => (0xe8b2, 5),
        "mp3" | "ogg" | "wav" | "m4a" | "flac" => (0xe8d6, 4),
        "xlsx" | "xls" | "csv" | "ods" => (0xe80a, 1),
        "pdf" => (0xea90, 7),
        "zip" | "7z" | "rar" | "tar" | "gz" => (0xe7b8, 2),
        "exe" | "msi" | "msix" => (0xe71d, 6),
        "lnk" | "url" => (0xe71b, 5),
        "htm" | "html" | "rs" | "js" | "py" | "cpp" | "json" | "css" | "toml" => (0xe943, 1),
        _ => (0xe8a5, 0),
    }
}
impl App {
    pub fn paint(&mut self, dc: H, dirty: Rect) {
        if self.w == 0 || dirty.w() <= 0 || dirty.h() <= 0 {
            return;
        }
        self.frames += 1;
        let fresh = self.canvas.is_none();
        let mut c = self
            .canvas
            .take()
            .unwrap_or_else(|| Canvas::new(self.w, self.ht, self.k));
        let clip = if fresh {
            r(0, 0, self.w, self.ht)
        } else {
            dirty.scale(1. / self.k).pad(1)
        };
        let state = c.save();
        c.clip(clip.x, clip.y, clip.w(), clip.h());
        self.draw(&mut c, clip);
        c.restore(state);
        c.flush();
        blit(dc, c.dc, dirty);
        self.canvas = Some(c);
        if self.frames == 1 {
            self.initial = self.start.elapsed().as_secs_f64() * 1000.;
            self.startup = crate::bench::process_age();
        }
        if self.loaded {
            self.loaded = false;
            self.last_ms = self.load_start.elapsed().as_secs_f64() * 1000.;
            if self.test.is_some() {
                post(self.h, PULSE);
            }
        }
    }
    fn hit_box(&mut self, b: Rect, a: A) {
        if b.w() > 0 && b.h() > 0 && a != A::None {
            self.hits.push(Hit { r: b, a });
        }
    }
    fn hot(&self, a: &A) -> f32 {
        if *a == A::None {
            return 0.;
        }
        if self.pressed == *a {
            return 1.6;
        }
        if self.hover == *a {
            return ease(self.anim_start, 105);
        }
        if self.last_hover == *a {
            return 1. - ease(self.anim_start, 105);
        }
        0.
    }
    fn button(
        &mut self,
        c: &mut Canvas,
        t: Theme,
        b: Rect,
        a: A,
        code: u32,
        label: &str,
        style: usize,
    ) {
        let (cx, cy) = mid(b);
        let (base, mut fg) = match style {
            1 => (t.primary, t.on),
            2 => (t.surface, t.ink),
            3 => (t.selected, t.blue),
            4 => (t.blue, if t.dark { 0xff112f59 } else { 0xffffffff }),
            5 => (t.paper, t.alert),
            _ => (0, t.ink),
        };
        if a == A::None {
            fg = mix(t.paper, t.sub, 0.43);
        }
        let v = self.hot(&a);
        let round = if b.h() > 42 { 17 } else { b.h() / 2 };
        if base != 0 || v > 0. {
            card(
                c,
                b,
                round,
                mix(
                    if base == 0 { t.paper } else { base },
                    if a == A::Exit { t.alert } else { fg },
                    v * 0.095,
                ),
            );
        }
        if !label.is_empty() {
            if code != 0 {
                c.glyph(code, b.x + 23, cy, 18, fg);
                c.text(label, b.x + 42, b.y, b.w() - 49, b.h(), 14, fg, 1, 0);
            } else {
                c.text(label, b.x, b.y, b.w(), b.h(), 14, fg, 1, 1);
            }
        } else {
            c.glyph(code, cx, cy, if style == 1 { 20 } else { 16 }, fg);
        }
        self.hit_box(b, a);
    }
    fn text_field(&mut self, c: &mut Canvas, t: Theme, b: Rect) {
        self.geo.editor = b;
        let chars: Vec<_> = self.edit.text.chars().collect();
        let max = (b.w() / 9).max(1) as usize;
        let start = self.edit.cursor.saturating_sub(max.saturating_sub(1));
        let line: String = chars.iter().skip(start).collect();
        let mut at = |i: usize| {
            c.measure(
                &chars[start..i.max(start).min(chars.len())]
                    .iter()
                    .collect::<String>(),
                15,
            )
            .min(b.w() - 1)
        };
        let x = at(self.edit.cursor);
        let anchor = at(self.edit.anchor);
        if anchor != x {
            c.card(
                b.x + x.min(anchor),
                b.y + (b.h() - 22) / 2,
                (x - anchor).abs(),
                22,
                3,
                t.selected,
            );
        }
        c.text(&line, b.x, b.y, b.w(), b.h(), 15, t.ink, 0, 0);
        if self.active {
            c.card(b.x + x, b.y + (b.h() - 19) / 2, 2, 19, 1, t.blue);
        }
    }
    fn frame(&mut self, c: &mut Canvas, t: Theme) {
        let side = self.geo.side;
        let (w, ht) = (self.w, self.ht);
        c.card(0, 0, w, ht, 0, t.bg);
        c.card(side, 55, w - side - 12, ht - 67, 25, t.paper);
        self.button(c, t, r(16, 10, 36, 36), A::Side, 0xe700, "", 0);
        if side > 110 {
            c.text("Pixel Files", 64, 6, side - 72, 43, 19, t.ink, 1, 0);
        }
        let nav_end = w - 174;
        let room = nav_end - side.max(66) - 45;
        let overflow = self.tabs.len() > (room / 117).max(1) as usize;
        let room = if overflow { room - 64 } else { room };
        let count = self.tabs.len();
        let visible = (room / 117).max(1) as usize;
        let start = (self.tab + 1)
            .saturating_sub(visible)
            .min(count.saturating_sub(visible));
        let tw = (room / count.min(visible) as i32).clamp(75, 207);
        let mut tx = side.max(66);
        if overflow {
            self.button(
                c,
                t,
                r(tx, 12, 31, 32),
                A::Tab((self.tab + count - 1) % count),
                0xe76b,
                "",
                0,
            );
            tx += 32;
        }
        for i in start..(start + visible).min(count) {
            let b = r(tx, 9, tw - 5, 39);
            let active = self.tab == i;
            let title = self.tabs[i]
                .path
                .as_deref()
                .map_or("Главная".to_string(), |p| self.title(p));
            if active || self.hot(&A::Tab(i)) > 0. {
                card(c, b, 19, if active { t.paper } else { t.subtle });
            }
            c.glyph(
                if self.tabs[i].path.is_none() {
                    0xe80f
                } else {
                    0xe8b7
                },
                tx + 22,
                28,
                16,
                if active { t.blue } else { t.sub },
            );
            c.text(
                &title,
                tx + 39,
                9,
                tw - 78,
                39,
                14,
                if active { t.ink } else { t.sub },
                1,
                0,
            );
            if matches!(self.pressed,A::Tab(j) if j!=i)
                && matches!(self.hover,A::Tab(j)|A::Close(j) if j==i)
            {
                let after = matches!(self.pressed,A::Tab(j) if j<i);
                c.card(
                    if after { b.r + 1 } else { b.x - 3 },
                    b.y + 6,
                    3,
                    b.h() - 12,
                    2,
                    t.blue,
                );
            }
            self.hit_box(b, A::Tab(i));
            self.button(
                c,
                t,
                r(tx + tw - 39, 14, 28, 28),
                A::Close(i),
                0xe711,
                "",
                0,
            );
            tx += tw;
        }
        if overflow {
            self.button(
                c,
                t,
                r(tx, 12, 31, 32),
                A::Tab((self.tab + 1) % count),
                0xe76c,
                "",
                0,
            );
            tx += 32;
        }
        self.button(c, t, r(tx + 1, 11, 34, 34), A::NewTab, 0xe710, "", 0);
        for (i, (a, code)) in [
            (A::Settings, 0xe713),
            (A::Min, 0xe921),
            (A::Max, if zoomed(self.h) { 0xe923 } else { 0xe922 }),
            (A::Exit, 0xe8bb),
        ]
        .into_iter()
        .enumerate()
        {
            self.button(c, t, r(w - 171 + 41 * i as i32, 10, 36, 36), a, code, "", 0);
        }
        if side < 60 {
            self.geo.aside_max = 0;
            return;
        }
        let narrow = side < 110;
        let active = self.path();
        let mut y = 73;
        self.side_row(c, t, y, A::Home, "Главная", 0xe80f, active.is_none());
        y += 52;
        let view = r(0, y, side, ht - y - 20);
        let mut rows: Vec<(String, Vec<Place>)> =
            vec![("Быстрый доступ".into(), self.places.clone())];
        if !self.prefs.favorites.is_empty() {
            rows.push(("Избранное".into(), self.favorites()));
        }
        if !self.disks.is_empty() {
            rows.push(("Этот компьютер".into(), self.disks.clone()));
        }
        let header = if narrow { 16 } else { 38 };
        let total = rows
            .iter()
            .map(|(_, v)| header + 40 * v.len() as i32 + 8)
            .sum::<i32>();
        self.geo.aside_max = (total + 44 - view.h()).max(0);
        self.aside = self.aside.min(self.geo.aside_max);
        y -= self.aside;
        let st = c.save();
        c.clip(0, view.y, side, view.h());
        for (label, items) in rows {
            if narrow {
                c.card(19, y + 6, 30, 1, 0, t.line);
            } else {
                c.text(&label, 27, y, side - 31, header, 13, t.sub, 1, 0);
            }
            y += header;
            for e in items {
                if y + 40 >= view.y && y < view.b {
                    let n = self.hits.len();
                    let sel = active.as_ref() == Some(&e.path);
                    let name = if e.kind == 6 && side < 205 {
                        format!("Диск {}", e.path.to_string_lossy().trim_end_matches('\\'))
                    } else {
                        e.name
                    };
                    self.side_row(c, t, y, A::Go(e.path), &name, e.icon, sel);
                    if let Some(hit) = self.hits.get_mut(n) {
                        hit.r.y = hit.r.y.max(view.y);
                        hit.r.b = hit.r.b.min(view.b);
                    }
                }
                y += 40;
            }
            y += 8;
        }
        if y + 39 >= view.y && y < view.b {
            self.side_row(c, t, y, A::Bin, "Корзина Windows", 0xe74d, false);
            if let Some(hit) = self.hits.last_mut() {
                hit.r.y = hit.r.y.max(view.y);
                hit.r.b = hit.r.b.min(view.b);
            }
        }
        c.restore(st);
        if self.geo.aside_max > 0 {
            c.card(
                side - 6,
                view.y + self.aside * (view.h() - 45) / self.geo.aside_max,
                3,
                45,
                2,
                t.line,
            );
        }
    }
    fn side_row(
        &mut self,
        c: &mut Canvas,
        t: Theme,
        y: i32,
        a: A,
        label: &str,
        glyph: u32,
        active: bool,
    ) {
        let side = self.geo.side;
        let b = r(12, y, side - 24, 39);
        let k = self.hot(&a);
        if active || k > 0. {
            card(
                c,
                b,
                20,
                if active {
                    t.selected
                } else {
                    mix(t.bg, t.blue, k * 0.09)
                },
            );
        }
        let color = if active { t.blue } else { t.ink };
        c.glyph(glyph, 35, y + 19, 18, color);
        if side > 110 {
            c.text(label, 57, y, side - 78, 39, 14, color, active as usize, 0);
        }
        self.hit_box(b, a);
    }
    fn address(&mut self, c: &mut Canvas, t: Theme) {
        let x = self.geo.side + 17;
        let mut end = self.w - 30;
        let folder = self.path().is_some();
        let clean = self.prefs.view[2] == 0;
        if folder && clean {
            let grid = self.current().grid;
            for (action, icon) in [
                (A::More, 0xe712),
                (A::Grid(!grid), if grid { 0xe8fd } else { 0xe80a }),
                (A::Create, 0xe8f4),
            ] {
                if end - x < 395 && action == A::Create {
                    continue;
                }
                end -= 38;
                self.button(c, t, r(end, 75, 36, 36), action, icon, "", 0);
            }
            end -= 6;
        }
        let avail = end - x;
        let compact = avail < 650;

        let buttons = [
            (A::Back, 0xe72b, !self.current().back.is_empty()),
            (A::Forward, 0xe72a, !self.current().next.is_empty()),
            (A::Up, 0xe74a, folder),
            (A::Refresh, 0xe72c, true),
        ];
        let mut left = x;
        for (a, g, on) in buttons {
            if compact
                && folder
                && (self.focus == Focus::Search
                    || !self.current().query.is_empty() && self.focus != Focus::Path)
            {
                continue;
            }
            if (compact && a == A::Forward && (self.current().next.is_empty() || avail < 410))
                || (!folder && a == A::Up)
                || (clean && a == A::Refresh && folder)
                || (avail < 290 && a == A::Up)
            {
                continue;
            }
            self.button(
                c,
                t,
                r(left, 76, 34, 34),
                if on { a } else { A::None },
                g,
                "",
                0,
            );
            left += 36;
        }
        left += 9;
        let search = if !folder {
            0
        } else if (self.focus == Focus::Search
            || !self.current().query.is_empty() && self.focus != Focus::Path)
            && compact
        {
            avail
        } else if compact
            || (clean && self.focus != Focus::Search && self.current().query.is_empty())
        {
            46
        } else {
            (avail * 27 / 100).min(326)
        };
        if search < avail {
            let b = r(
                left,
                70,
                end - left - search - if search > 0 { 10 } else { 0 },
                46,
            );
            card(c, b, 23, t.surface);
            self.hit_box(b, A::Path);
            if self.focus == Focus::Path {
                card(c, b.pad(-1), 22, t.blue);
                card(c, b.pad(-3), 21, t.paper);
                self.text_field(c, t, r(left + 15, 70, b.w() - 30, 46));
            } else {
                c.glyph(0xe80f, left + 24, 93, 17, t.blue);
                self.hit_box(r(left + 6, 74, 34, 38), A::Home);
                let mut bx = left + 44;
                if let Some(p) = self.path() {
                    let mut parts = vec![];
                    let mut used = 0;
                    for path in p.ancestors().take(12) {
                        let label = self.title(path);
                        let width = (c.measure(&label, 14) + 17).min(b.w() - 83).max(29);
                        if !parts.is_empty() && width + used + 42 > b.w() - 60 {
                            break;
                        }
                        parts.push((path.to_owned(), label, width));
                        used += width + 21;
                    }
                    for (q, label, width) in parts.into_iter().rev() {
                        c.glyph(0xe76c, bx + 7, 93, 11, t.sub);
                        bx += 18;
                        let chip = r(bx, 76, width.min(b.r - bx - 15), 34);
                        if self.hover == A::Go(q.clone()) {
                            card(c, chip, 13, t.selected);
                        }
                        c.text(
                            &label,
                            bx + 7,
                            76,
                            chip.w() - 12,
                            34,
                            14,
                            t.ink,
                            if q == p { 1 } else { 0 },
                            0,
                        );
                        self.hit_box(chip, if q == p { A::Path } else { A::Go(q) });
                        bx += width;
                    }
                } else {
                    c.text("Главная", bx, 70, b.w() - 60, 46, 15, t.ink, 1, 0);
                }
            }
        }
        if folder {
            let b = r(end - search, 70, search, 46);
            if self.focus == Focus::Search {
                card(c, b, 23, t.blue);
                card(c, b.pad(-2), 22, t.paper);
            } else {
                card(c, b, 23, t.surface);
            }
            self.hit_box(b, A::Find);
            c.glyph(0xe721, b.x + 23, 93, 18, t.sub);
            if search > 48 {
                if self.focus == Focus::Search {
                    self.text_field(c, t, r(b.x + 44, 70, search - 83, 46));
                } else {
                    let q = &self.current().query;
                    c.text(
                        if q.is_empty() {
                            "Поиск в папке"
                        } else {
                            q
                        },
                        b.x + 43,
                        70,
                        search - 60,
                        46,
                        14,
                        if q.is_empty() { t.sub } else { t.ink },
                        0,
                        0,
                    );
                }
                if self.focus == Focus::Search || !self.current().query.is_empty() {
                    self.button(c, t, r(end - 39, 76, 34, 34), A::Clear, 0xe711, "", 0);
                }
            }
        }
    }
    fn tools(&mut self, c: &mut Canvas, t: Theme) {
        let left = self.geo.side + 22;
        let end = self.w - 33;
        let mut x = left;
        let active = !self.sel.is_empty();
        let full = end - left >= 623;
        let actions = [
            (A::Cut, 0xe8c6, active),
            (A::Copy, 0xe8c8, active),
            (A::Paste, 0xe77f, true),
            (A::Rename, 0xe8ac, self.sel.len() == 1),
            (A::Recycle, 0xe74d, active),
        ];
        for (a, g, on) in actions {
            if !full && matches!(a, A::Cut | A::Rename) {
                continue;
            }
            self.button(
                c,
                t,
                r(x, 130, 34, 34),
                if on { a } else { A::None },
                g,
                "",
                0,
            );
            x += 38;
        }
        if full {
            c.card(x + 3, 137, 1, 21, 0, t.line);
            x += 14;
        }
        let sortw = if full { 139 } else { 34 };
        self.button(
            c,
            t,
            r(x, 130, sortw, 34),
            A::SortMenu,
            0xe8cb,
            if full { "Сортировка" } else { "" },
            0,
        );
        let grid = self.current().grid;
        c.card(end - 134, 128, 86, 38, 19, t.surface);
        for (j, g) in [0xea37, 0xf0e2].into_iter().enumerate() {
            self.button(
                c,
                t,
                r(end - 132 + j as i32 * 41, 130, 41, 34),
                A::Grid(j == 1),
                g,
                "",
                if grid == (j == 1) { 3 } else { 2 },
            );
        }
        self.button(c, t, r(end - 34, 130, 34, 34), A::More, 0xe712, "", 0);
        c.line((left - 2) as f32, 176., (end + 4) as f32, 176., 1., t.line);
    }
    pub(crate) fn draw(&mut self, c: &mut Canvas, clip: Rect) {
        self.hits.clear();
        self.geo.side = if self.prefs.view[1] == 2 {
            10
        } else if self.w < 794 || self.prefs.view[1] == 1 {
            70
        } else if self.w < 986 {
            193
        } else {
            218
        };
        let t = Theme::new(self.prefs.dark, self.accent);
        self.frame(c, t);
        self.address(c, t);
        if self.current().path.is_none() {
            self.home(c, t);
        } else {
            if self.prefs.view[2] != 0 {
                self.tools(c, t);
            }
            self.directory(c, t, clip);
        }
        self.overlays(c, t);
        if !self.hint.is_empty()
            && self.modal.is_none()
            && self.popup.is_none()
            && !self.dragging
            && self.pressed == A::None
        {
            let width = (c.measure(&self.hint, 13) + 26).min(self.w - 24);
            let x = (self.pointer.0 - 24).clamp(10, self.w - width - 10);
            let y = if self.pointer.1 + 63 < self.ht {
                self.pointer.1 + 23
            } else {
                self.pointer.1 - 41
            };
            c.card(x, y, width, 32, 13, t.ink);
            c.text(&self.hint, x + 10, y, width - 20, 32, 13, t.paper, 0, 1);
        }
        if self.focus == Focus::Tools && self.keyboard != A::None {
            if let Some(hit) = self.hits.iter().find(|b| b.a == self.keyboard) {
                let b = hit.r;
                c.card(b.x + 9, b.b - 3, b.w() - 18, 3, 2, t.blue);
            }
        }
    }
}
impl App {
    fn scroll_box(
        &mut self,
        c: &Canvas,
        t: Theme,
        b: Rect,
        total: i32,
        step: i32,
        cols: i32,
    ) -> i32 {
        let max = (total - b.h()).max(0);
        if let Some(i) = self.scroll_to.take() {
            self.cur().scroll = ((i as i32 / cols.max(1)) * step - b.h() / 2).max(0);
        }
        let p = self.current().scroll.clamp(0, max);
        if self.pending.is_none() || !self.list.is_empty() {
            self.cur().scroll = p;
        }
        let g = &mut self.geo;
        g.body = b;
        g.cols = cols;
        g.step = step;
        g.max = max;
        g.track = r(b.r - 7, b.y, 5, b.h());
        g.thumb = Rect::default();
        if max > 0 {
            let h = (b.h() * b.h() / total.max(1)).max(29).min(b.h());
            let y = b.y + ((b.h() - h) as i64 * p as i64 / max as i64) as i32;
            g.thumb = r(b.r - 7, y, 5, h);
            card(
                c,
                g.thumb,
                3,
                if self.pressed == A::Scroll {
                    t.blue
                } else {
                    mix(t.paper, t.sub, 0.34)
                },
            );
        }
        p
    }
    fn home(&mut self, c: &mut Canvas, t: Theme) {
        let x = self.geo.side + 30;
        let w = self.w - x - 42;
        let b = r(x - 10, 132, w + 30, self.ht - 161);
        let cols = if w < 570 {
            2
        } else if w < 1130 {
            3
        } else {
            4
        };
        let mut sections = vec![("Папки", self.places.clone())];
        if !self.prefs.favorites.is_empty() {
            sections.push(("Избранное", self.favorites()));
        }
        if !self.disks.is_empty() {
            sections.push(("Диски", self.disks.clone()));
        }
        let length = sections
            .iter()
            .map(|(_, p)| 64 + (p.len() as i32 + cols - 1) / cols * 119)
            .sum::<i32>();
        let mut y = b.y - self.scroll_box(c, t, b, length, 72, cols)
            + (6. * (1. - ease(self.nav_start, 145))) as i32;
        let st = c.save();
        c.clip(b.x, b.y, b.w() - 9, b.h());
        let pitch = (w + 14) / cols;
        for (name, items) in sections {
            c.text(name, x, y + 1, w - 50, 42, 21, t.ink, 1, 0);
            if name == "Папки" && y + 4 >= b.y {
                self.button(c, t, r(x + w - 37, y + 4, 36, 36), A::More, 0xe712, "", 0);
            }
            y += 53;
            for (i, e) in items.iter().enumerate() {
                let cell = r(
                    x + i as i32 % cols * pitch,
                    y + i as i32 / cols * 119,
                    pitch - 14,
                    105,
                );
                if !cell.intersects(b) {
                    continue;
                }
                let act = A::Go(e.path.clone());
                let v = self.hot(&act);
                let (bg, front, fg) = t.tint(e.kind);
                if e.kind == 6 {
                    card(c, cell, 21, mix(t.surface, t.blue, v * 0.09));
                    c.glyph(e.icon, cell.x + 29, cell.y + 30, 21, t.blue);
                    c.text(
                        &e.name,
                        cell.x + 51,
                        cell.y + 13,
                        cell.w() - 60,
                        32,
                        15,
                        t.ink,
                        1,
                        0,
                    );
                    if let Some((free, total)) = e.space {
                        let fill = (cell.w() - 36) as f64 * (1. - free as f64 / total as f64);
                        c.card(
                            cell.x + 18,
                            cell.y + 53,
                            cell.w() - 36,
                            7,
                            4,
                            mix(t.surface, t.blue, 0.14),
                        );
                        c.card(
                            cell.x + 18,
                            cell.y + 53,
                            fill.round() as i32,
                            7,
                            4,
                            if free < total / 10 { t.alert } else { t.blue },
                        );
                        c.text(
                            &format!("Свободно {} из {}", size(free), size(total)),
                            cell.x + 18,
                            cell.y + 65,
                            cell.w() - 30,
                            28,
                            13,
                            t.sub,
                            0,
                            0,
                        );
                    } else {
                        c.text(
                            &e.path.to_string_lossy(),
                            cell.x + 20,
                            cell.y + 49,
                            cell.w() - 40,
                            30,
                            15,
                            t.sub,
                            0,
                            0,
                        );
                    }
                } else {
                    card(
                        c,
                        cell,
                        23,
                        mix(bg, if t.dark { front } else { fg }, v * 0.09),
                    );
                    folder(
                        c,
                        cell.x + 18,
                        cell.y + 15 - (v * 2.) as i32,
                        47,
                        front,
                        fg,
                        e.icon,
                    );
                    c.glyph(
                        0xe8a7,
                        cell.r - 25,
                        cell.y + 27,
                        14,
                        if t.dark { front } else { fg },
                    );
                    c.text(
                        &e.name,
                        cell.x + 19,
                        cell.y + 61,
                        cell.w() - 32,
                        31,
                        16,
                        t.ink,
                        1,
                        0,
                    );
                }
                let mut target = cell;
                target.y = target.y.max(b.y);
                target.b = target.b.min(b.b);
                self.hit_box(target, act);
            }
            y += 11 + (items.len() as i32 + cols - 1) / cols * 119;
        }
        c.restore(st);
    }
    fn directory(&mut self, c: &mut Canvas, t: Theme, clip: Rect) {
        let grid = self.current().grid;
        let left = self.geo.side + 19;
        let end = self.w - 32;
        let width = end - left;
        let both = width > 590;
        let full = width > 686 && self.prefs.view[6] != 0;
        let small = width < 525;
        let date = end - 163 - if both { 110 } else { 0 };
        let kind = date - 113;
        let size_x = end - 107;
        let name_end = if full {
            kind - 5
        } else if small {
            size_x - 5
        } else {
            date - 5
        };
        let clean = self.prefs.view[2] == 0;
        let dy = if clean { 51 } else { 0 };
        let y = if grid { 186 - dy } else { 218 - dy };
        if !grid {
            for (x, w, sort) in [
                (left + 49, name_end - left - 50, data::Sort::Name),
                (kind, 102, data::Sort::Type),
                (date, 154, data::Sort::Date),
                (size_x, 93, data::Sort::Size),
            ] {
                if sort == data::Sort::Type && !full
                    || sort == data::Sort::Date && small
                    || sort == data::Sort::Size && !both && !small
                {
                    continue;
                }
                let active = self.current().sort == sort;
                let fg = if active { t.blue } else { t.sub };
                let text = sort.name();
                c.text(text, x, 177 - dy, w, 39, 13, fg, 1, 0);
                if active {
                    let tw = c.measure(text, 13);
                    c.glyph(
                        if self.current().desc { 0xe74b } else { 0xe74a },
                        x + tw + 14,
                        196 - dy,
                        12,
                        fg,
                    );
                }
                self.hit_box(r(x - 6, 179 - dy, w, 35), A::Sort(sort));
            }
        }
        let footer =
            self.prefs.view[7] == 0 || (!self.sel.is_empty() && clean) || self.work.is_some();
        let b = r(
            left - 3,
            y,
            width + 12,
            self.ht - y - if footer { 60 } else { 23 },
        );
        self.hit_box(b, A::Blank);
        let (tile_w, tile_h, icon) = match self.prefs.view[8] {
            1 => (113, 101, 34),
            2 => (184, 154, 60),
            _ => (141, 125, 46),
        };
        let step = if grid {
            tile_h
        } else {
            match self.prefs.view[0] {
                1 => 34,
                2 => 52,
                _ => 42,
            }
        };
        let cols = if grid {
            ((width - 7) / tile_w).max(2)
        } else {
            1
        };
        let total = ((self.list.len() as i32 + cols - 1) / cols) * step;
        let scroll = self.scroll_box(c, t, b, total, step, cols);
        let st = c.save();
        c.clip(b.x, b.y, b.w() - 11, b.h());
        if self.list.is_empty() {
            let (cx, cy) = mid(b);
            let (icon, main, sub, button) = if self.pending.is_some() {
                (
                    0xe895,
                    "Открываем папку",
                    if self.count == 0 {
                        "Читаем содержимое…".into()
                    } else {
                        format!("Прочитано объектов: {}", self.count)
                    },
                    Some(("Отмена", A::Stop)),
                )
            } else if !self.error.is_empty() {
                (
                    0xe72e,
                    "Папка недоступна",
                    self.error.clone(),
                    Some(("Повторить", A::Refresh)),
                )
            } else if !self.current().query.is_empty() {
                (
                    0xe721,
                    "Ничего не найдено",
                    "Попробуйте другое имя".into(),
                    Some(("Сбросить поиск", A::Clear)),
                )
            } else {
                (
                    0xe8b7,
                    "Папка пуста",
                    "Здесь пока нет видимых файлов".into(),
                    Some(("Создать папку", A::Create)),
                )
            };
            let big = b.h() >= 195;
            if big {
                badge(
                    c,
                    cx - 32,
                    cy - 93,
                    64,
                    icon,
                    if self.error.is_empty() { 0 } else { 7 },
                    t,
                );
            }
            let top = if big { cy - 21 } else { cy - 44 };
            c.text(main, left, top, width, 31, 20, t.ink, 1, 1);
            if b.h() >= 110 {
                c.text(&sub, left + 16, top + 33, width - 32, 25, 14, t.sub, 0, 1);
            }
            if let Some((label, a)) = button {
                self.button(
                    c,
                    t,
                    r(cx - 79, top + if b.h() >= 110 { 70 } else { 38 }, 158, 38),
                    a,
                    0,
                    label,
                    1,
                );
            }
        }
        let pitch = (width - 1) / cols;
        let from = scroll / step * cols;
        let until = (((scroll + b.h()) / step + 2) * cols).min(self.list.len() as i32);
        let enter = (6. * (1. - ease(self.nav_start, 145))) as i32;
        let cut_active =
            !self.cut.is_empty() && unsafe { GetClipboardSequenceNumber() } == self.cut_seq;
        for index in from..until {
            let i = index as usize;
            let y = b.y + (index / cols) * step - scroll + enter;
            let row = if grid {
                r(left + index % cols * pitch, y + 3, pitch - 7, step - 7)
            } else {
                r(left, y + 1, width - 3, step - 2)
            };
            if !row.intersects(b) {
                continue;
            }
            let mut hit = row;
            hit.y = hit.y.max(b.y);
            hit.b = hit.b.min(b.b);
            self.hit_box(hit, A::Item(i));
            if !clip.intersects(row) {
                continue;
            }
            let e = &self.files[self.list[i]];
            let selected = self.sel.contains(&i);
            let v = self.hot(&A::Item(i));
            let background = if selected {
                t.selected
            } else if grid {
                mix(t.paper, t.surface, if t.dark { 0.53 } else { 0.85 })
            } else {
                t.paper
            };
            if selected || grid || v > 0. {
                card(
                    c,
                    row,
                    if grid { 19 } else { 15 },
                    mix(background, t.blue, v * 0.075),
                );
            }
            let (cx, cy) = mid(row);
            let (ix, iy, dim) = if grid {
                (cx - icon / 2, y + (step - icon - 44) / 2, icon)
            } else {
                (left + 12, cy - 13, 26)
            };
            if e.dir {
                let (_, fg, ink) = t.tint(0);
                folder(c, ix, iy + dim / 9, dim, fg, ink, 0);
            } else {
                let key = e.ext();
                if self.icons.len() >= 128 && !self.icons.contains_key(key) {
                    self.icons.clear();
                }
                let (code, color) = *self
                    .icons
                    .entry(key.to_string())
                    .or_insert_with(|| file_icon(key));
                badge(c, ix, iy, dim, code, color, t);
            }
            if e.link || e.ext() == "lnk" {
                c.card(ix - 3, iy + dim - 11, 14, 14, 7, t.paper);
                c.glyph(0xe8a7, ix + 4, iy + dim - 4, 10, t.blue);
            }
            let fg = if cut_active && self.file(i).is_some_and(|p| self.cut.contains(&p)) {
                t.sub
            } else {
                t.ink
            };
            if grid {
                let extra = !e.dir && self.prefs.view[9] == 0;
                c.text(
                    &e.name,
                    row.x + 8,
                    y + step - if extra { 54 } else { 45 },
                    row.w() - 16,
                    24,
                    14,
                    fg,
                    1,
                    1,
                );
                if extra {
                    c.text(
                        &size(e.bytes),
                        row.x + 10,
                        y + step - 31,
                        row.w() - 20,
                        18,
                        12,
                        t.sub,
                        0,
                        1,
                    );
                }
                if selected {
                    c.circle((row.r - 17) as f32, (row.y + 17) as f32, 10., t.primary);
                    c.glyph(0xe73e, row.r - 17, row.y + 17, 12, t.on);
                }
            } else {
                c.text(
                    &e.name,
                    left + 49,
                    y,
                    name_end - left - 56,
                    step,
                    14,
                    fg,
                    selected as usize,
                    0,
                );
                if full {
                    c.text(&e.kind(), kind, y, 89, step, 13, t.sub, 0, 0);
                }
                if !small {
                    c.text(&date_fmt(e.stamp), date, y, 160, step, 13, t.sub, 0, 0);
                }
                if both || small {
                    c.text(
                        &if e.dir {
                            "—".to_string()
                        } else {
                            size(e.bytes)
                        },
                        size_x - 17,
                        y,
                        101,
                        step,
                        13,
                        t.sub,
                        0,
                        2,
                    );
                }
            }
        }
        if let Some(m) = self.rubber.as_ref().filter(|m| m.active) {
            let (x, y) = m.start;
            let (xx, yy) = m.pos;
            let x0 = x.min(xx);
            let y0 = y.min(yy) - scroll;
            let w = (x - xx).abs().max(2);
            let h = (y - yy).abs().min(1000000).max(2);
            let y1 = y0.max(b.y - 3);
            let y2 = (y0 + h).min(b.b + 3);
            if y2 > y1 {
                c.card(x0, y1, w, y2 - y1, 5, (t.blue & 0xffffff) | 0x27000000);
                c.card(x0, y1, w, 1, 0, t.blue);
                c.card(x0, y2 - 1, w, 1, 0, t.blue);
                c.card(x0, y1, 1, y2 - y1, 0, t.blue);
                c.card(x0 + w - 1, y1, 1, y2 - y1, 0, t.blue);
            }
        }
        c.restore(st);
        if !footer {
            return;
        }
        let bottom = self.ht - 56;
        c.card(left, bottom, width, 1, 0, t.line);
        let status = if !self.sel.is_empty() {
            format!("Выбрано: {} из {}", self.sel.len(), self.list.len())
        } else if !self.current().query.is_empty() {
            format!("Найдено: {} из {}", self.list.len(), self.files.len())
        } else if self.skipped > 0 {
            format!(
                "Объектов: {}   ·   Пропущено: {}",
                self.list.len(),
                self.skipped
            )
        } else {
            format!("Объектов: {}", self.list.len())
        };
        c.text(
            &status,
            left + 10,
            bottom + 1,
            width - 185,
            41,
            13,
            t.sub,
            0,
            0,
        );
        if !self.sel.is_empty() && clean && self.work.is_none() {
            let mut x = end;
            for (action, icon) in [
                (A::Recycle, 0xe74d),
                (A::Rename, 0xe8ac),
                (A::Cut, 0xe8c6),
                (A::Copy, 0xe8c8),
            ] {
                if action == A::Rename && self.sel.len() != 1 {
                    continue;
                }
                x -= 42;
                self.button(c, t, r(x, bottom + 4, 37, 34), action, icon, "", 0);
            }
        } else if self.prefs.hidden {
            c.text(
                "Включены скрытые файлы",
                end - 212,
                bottom + 1,
                200,
                41,
                12,
                t.blue,
                1,
                2,
            );
        }
    }
    fn settings_card(&mut self, c: &mut Canvas, t: Theme) {
        let (w, h) = (self.w, self.ht);
        let (cw, ch) = ((w - 28).min(564), (h - 18).min(396));
        let (x, y) = ((w - cw) / 2, (h - ch) / 2);
        c.card(0, 0, w, h, 0, 0x69071020);
        c.shadow(x, y, cw, ch, 30);
        c.card(x, y, cw, ch, 30, t.raised);
        c.text("Настройки", x + 26, y + 12, cw - 100, 43, 23, t.ink, 1, 0);
        self.button(
            c,
            t,
            r(x + cw - 54, y + 15, 36, 36),
            A::Cancel,
            0xe711,
            "",
            0,
        );
        let tab_width = (cw - 40) / 3;
        for (i, label) in ["Вид", "Оформление", "Windows"].iter().enumerate() {
            self.button(
                c,
                t,
                r(x + 18 + tab_width * i as i32, y + 61, tab_width - 3, 37),
                A::PrefPage(i as u8),
                0,
                label,
                if self.settings_tab as usize == i {
                    1
                } else {
                    2
                },
            );
        }
        if self.settings_tab != 2 {
            let rows: &[(usize, &str, &[&str])] = if self.settings_tab == 0 {
                &[
                    (0, "Высота строк", &["Обычно", "Плотно", "Просторно"]),
                    (1, "Навигация", &["Авто", "Значки", "Скрыть"]),
                    (2, "Команды", &["Кратко", "Вся панель"]),
                    (6, "Столбец «Тип»", &["Скрыть", "Показать"]),
                    (7, "Строка состояния", &["Показать", "Скрыть"]),
                ]
            } else {
                &[
                    (3, "Тема", &["Pixel", "Светлая", "Тёмная"]),
                    (4, "Цвет", &["Pixel", "", "", "", ""]),
                    (5, "Анимации", &["Как в Pixel", "Выключить"]),
                    (8, "Плитки", &["Обычно", "Мельче", "Крупнее"]),
                    (9, "Размер файла", &["Показать", "Скрыть"]),
                ]
            };
            let step = ((ch - 126) / 5).min(53);
            let size = (step - 6).clamp(24, 37);
            for (i, &(k, label, choices)) in rows.iter().enumerate() {
                let row = y + 110 + i as i32 * step;
                let right = (cw * 61 / 100).min(330);
                let x1 = x + cw - right - 20;
                let unit = right / choices.len() as i32;
                c.text(label, x + 24, row, x1 - x - 27, step, 14, t.ink, 1, 0);
                for (j, name) in choices.iter().enumerate() {
                    let on = self.prefs.view[k] as usize == j;
                    let b = r(
                        x1 + j as i32 * unit,
                        row + (step - size) / 2,
                        unit - 3,
                        size,
                    );
                    let a = A::Customize(k, j as u8);
                    if k == 4 && j > 0 {
                        let (cx, cy) = mid(b);
                        let fill = [0, 0xffc8a4fe, 0xff61c7a6, 0xffff9980, 0xff76b6ff][j];
                        if on || self.hover == a {
                            card(c, b, 16, t.selected);
                        }
                        c.circle(cx as f32, cy as f32, 13., fill);
                        if on {
                            c.glyph(0xe73e, cx, cy, 14, 0xff152031);
                        }
                        self.hit_box(b, a);
                    } else {
                        self.button(c, t, b, a, 0, name, if on { 3 } else { 2 });
                    }
                }
            }
            return;
        }
        let note = if self.changing {
            "Сохраняем настройки Windows…"
        } else if self.integrated {
            if self.registered {
                "Открывать по умолчанию в Pixel Files"
            } else {
                "Требуется восстановление"
            }
        } else {
            "Открывать по умолчанию в Pixel Files"
        };
        let rows = [
            (
                A::Associations,
                0xe8b7,
                "Папки и диски",
                note,
                self.integrated,
            ),
            (
                A::Separate,
                0xe78b,
                "Отдельные окна",
                "Открывать новое окно вместо вкладки",
                self.prefs.separate,
            ),
            (
                A::Shortcut,
                0xe765,
                "Ctrl + Alt + E",
                if self.prefs.shortcut && !self.hotkey {
                    "Сочетание занято другим окном"
                } else {
                    "Открывать главную, пока Pixel Files запущен"
                },
                self.hotkey,
            ),
        ];
        for (i, (a, icon, title, hint, checked)) in rows.into_iter().enumerate() {
            let step = ((ch - 142) / 3).min(77);
            let b = r(x + 16, y + 106 + i as i32 * step, cw - 32, step - 3);
            let focus = self.keyboard == a;
            if focus {
                card(c, b.pad(2), 19, t.blue);
            }
            card(c, b, 17, mix(t.surface, t.selected, self.hot(&a).min(1.)));
            c.glyph(icon, b.x + 29, b.y + 32, 21, t.blue);
            c.text(title, b.x + 55, b.y + 8, b.w() - 127, 25, 16, t.ink, 1, 0);
            c.text(hint, b.x + 55, b.y + 32, b.w() - 127, 23, 13, t.sub, 0, 0);
            let sx = b.r - 61;
            c.card(
                sx,
                b.y + 20,
                44,
                26,
                13,
                if checked { t.blue } else { t.sub },
            );
            if !checked {
                c.card(sx + 2, b.y + 22, 40, 22, 11, t.surface);
            }
            let size = if checked { 20 } else { 15 };
            c.card(
                sx + if checked { 21 } else { 6 },
                b.y + 33 - size / 2,
                size,
                size,
                10,
                if checked { t.raised } else { t.sub },
            );
            self.hit_box(b, a);
        }
        let footer = if self.toast.is_empty() {
            "Win + E и системные окна остаются у Windows"
        } else {
            &self.toast
        };
        c.text(footer, x + 17, y + ch - 36, cw - 34, 29, 13, t.sub, 0, 1);
    }
    fn overlays(&mut self, c: &mut Canvas, t: Theme) {
        let (w, h) = (self.w, self.ht);
        if let Some(op) = &self.work {
            let progress = op.state.pct.load(Relaxed);
            let text = if op.state.cancelled() {
                "Отменяем…"
            } else {
                op.label
            };
            let end = w - 29;
            let x = self.geo.side + 14;
            let y = h - 58;
            c.card(x, y, end - x, 42, 20, t.surface);
            c.text(
                &format!("{text}   {progress}%"),
                x + 18,
                y,
                200,
                42,
                13,
                t.ink,
                1,
                0,
            );
            if end - x > 385 {
                c.card(x + 225, y + 18, end - x - 340, 6, 3, t.line);
                c.card(
                    x + 225,
                    y + 18,
                    (end - x - 340) * progress as i32 / 100,
                    6,
                    3,
                    t.blue,
                );
            }
            self.button(c, t, r(end - 105, y + 3, 100, 36), A::Stop, 0, "Отмена", 3);
        }
        if let Some(p) = self.popup.as_ref() {
            let rows = p.rows.clone();
            let active = p.active;
            let count = rows.len() as i32;
            let step = ((h - 44) / count).min(41);
            let height = step * count + 20;
            let width = 256;
            let x = p.x.clamp(12, (w - width - 14).max(12));
            let y = p.y.clamp(12, (h - height - 15).max(12));
            self.hits.clear();
            c.shadow(x, y, width, height, 23);
            c.card(x, y, width, height, 23, t.raised);
            self.hit_box(r(x, y, width, height), A::Popup);
            for (i, Row(g, label, a)) in rows.into_iter().enumerate() {
                let row = r(x + 7, y + 10 + i as i32 * step, width - 14, step);
                if self.hover == a || self.hover == A::None && active == i {
                    card(c, row, 17, t.subtle);
                }
                let fg = if a == A::Recycle { t.alert } else { t.ink };
                c.glyph(g, x + 31, row.y + step / 2, 17, fg);
                c.text(&label, x + 56, row.y, width - 67, step, 14, fg, 0, 0);
                self.hit_box(row, a);
            }
        }
        if let Some(m) = self.modal.clone() {
            self.hits.clear();
            if matches!(m, Modal::Settings) {
                self.settings_card(c, t);
                return;
            }
            let input = matches!(m, Modal::Create | Modal::CreateText | Modal::Rename(_));
            let error = matches!(m, Modal::Error(_));
            let (title, sub, button) = match m {
                Modal::Settings => unreachable!(),
                Modal::ConfirmDefault(on) => {
                    if on {
                        (
                            "Открывать папки в Pixel Files?",
                            "Папки и диски только в вашей учётной записи.".into(),
                            "Включить",
                        )
                    } else {
                        (
                            "Вернуть Проводник?",
                            "Восстановим прежнее открытие папок и дисков.".into(),
                            "Вернуть",
                        )
                    }
                }
                Modal::CreateText => ("Текстовый документ", "".into(), "Создать"),
                Modal::Create => ("Новая папка", "".into(), "Создать"),
                Modal::Rename(_) => ("Переименовать", "".into(), "Сохранить"),
                Modal::Delete(v) => (
                    "Переместить в корзину?",
                    if v.len() == 1 {
                        display(&v[0])
                    } else {
                        format!("Выбрано объектов: {}", v.len())
                    },
                    "В корзину",
                ),
                Modal::Drop(v, p, moving) => (
                    if moving {
                        "Переместить файлы?"
                    } else {
                        "Скопировать файлы?"
                    },
                    format!("{}  →  {}", v.len(), self.title(&p)),
                    if moving {
                        "Переместить"
                    } else {
                        "Копировать"
                    },
                ),
                Modal::Error(s) => ("Не удалось выполнить", s, "Понятно"),
            };
            c.card(0, 0, w, h, 0, 0x640c1827);
            let x = (w - 442) / 2;
            let y = (h - 217) / 2;
            c.shadow(x, y, 442, 217, 28);
            c.card(x, y, 442, 217, 28, t.raised);
            c.text(title, x + 26, y + 17, 395, 43, 21, t.ink, 1, 0);
            if input {
                let b = r(x + 24, y + 73, 394, 49);
                card(c, b, 16, t.blue);
                card(c, b.pad(-2), 14, t.paper);
                self.text_field(c, t, b.pad(-10));
                self.hit_box(b, A::Field);
            } else {
                c.text(&sub, x + 26, y + 68, 389, 36, 15, t.sub, 0, 0);
                if let Some(Modal::ConfirmDefault(on)) = self.modal {
                    c.text(
                        if on {
                            "Сначала сохраним резервную копию настроек."
                        } else {
                            "Файлы и избранное останутся на месте."
                        },
                        x + 26,
                        y + 104,
                        390,
                        25,
                        13,
                        t.sub,
                        0,
                        0,
                    );
                }
                if matches!(self.modal, Some(Modal::Delete(_))) {
                    c.text(
                        "Если корзина недоступна, операция отменится.",
                        x + 26,
                        y + 104,
                        390,
                        25,
                        13,
                        t.sub,
                        0,
                        0,
                    );
                }
            }
            if !error {
                self.button(
                    c,
                    t,
                    r(x + 165, y + 151, 108, 43),
                    A::Cancel,
                    0,
                    "Отмена",
                    2,
                );
            }
            self.button(c, t, r(x + 282, y + 151, 135, 43), A::OK, 0, button, 4);
        }
        if !self.toast.is_empty() || self.dragging {
            let txt = if self.dragging {
                "На папку или вкладку   ·   Ctrl для копии"
            } else {
                &self.toast
            };
            let width = (c.measure(txt, 14) + 48).min(w - 48);
            let x = (w - width) / 2;
            let y = if self.modal.is_some() {
                h - 53
            } else {
                h - 112
            };
            c.card(x, y, width, 44, 19, t.ink);
            c.text(txt, x + 10, y, width - 20, 44, 14, t.paper, 1, 1);
        }
    }
}
fn date_fmt(ft: u64) -> String {
    crate::win::date(ft)
}
