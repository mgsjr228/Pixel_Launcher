//! Reusable BGRA primitives adapted from Pixel Desktop 4.0.
use crate::wide;
use std::{collections::HashMap, ptr::null_mut};
pub type C = u32;
type H = isize;
#[repr(C)]
struct Startup {
    version: u32,
    callback: H,
    thread: i32,
    codecs: i32,
}
#[repr(C)]
struct RectF(f32, f32, f32, f32);
#[repr(C)]
pub struct Guid(pub u32, pub u16, pub u16, pub [u8; 8]);
#[link(name = "gdiplus")]
extern "system" {
    fn GdiplusStartup(token: &mut H, s: &Startup, output: H) -> i32;
    fn GdipCreateBitmapFromScan0(
        w: i32,
        h: i32,
        stride: i32,
        format: i32,
        bits: *mut u8,
        image: &mut H,
    ) -> i32;
    fn GdipGetImageGraphicsContext(img: H, g: &mut H) -> i32;
    fn GdipSetSmoothingMode(g: H, mode: i32) -> i32;
    fn GdipSetTextRenderingHint(g: H, mode: i32) -> i32;
    fn GdipSetPixelOffsetMode(g: H, mode: i32) -> i32;
    fn GdipSetPageUnit(g: H, unit: i32) -> i32;
    fn GdipScaleWorldTransform(g: H, x: f32, y: f32, order: i32) -> i32;
    fn GdipSaveGraphics(g: H, state: &mut u32) -> i32;
    fn GdipRestoreGraphics(g: H, state: u32) -> i32;
    fn GdipSetClipRectI(g: H, x: i32, y: i32, w: i32, h: i32, mode: i32) -> i32;
    fn GdipDeleteGraphics(g: H) -> i32;
    fn GdipDisposeImage(img: H) -> i32;
    fn GdipFlush(g: H, mode: i32) -> i32;
    fn GdipCreateSolidFill(color: C, b: &mut H) -> i32;
    fn GdipSetSolidFillColor(b: H, color: C) -> i32;
    fn GdipDeleteBrush(b: H) -> i32;
    fn GdipFillEllipse(g: H, b: H, x: f32, y: f32, w: f32, h: f32) -> i32;
    fn GdipFillRectangleI(g: H, b: H, x: i32, y: i32, w: i32, h: i32) -> i32;
    fn GdipFillPolygon(g: H, b: H, pts: *const [f32; 2], n: i32, mode: i32) -> i32;
    fn GdipCreatePath(mode: i32, p: &mut H) -> i32;
    fn GdipResetPath(p: H) -> i32;
    fn GdipAddPathArcI(p: H, x: i32, y: i32, w: i32, h: i32, from: f32, sweep: f32) -> i32;
    fn GdipClosePathFigure(p: H) -> i32;
    fn GdipFillPath(g: H, b: H, p: H) -> i32;
    fn GdipDeletePath(p: H) -> i32;
    fn GdipCreatePen1(c: C, width: f32, unit: i32, p: &mut H) -> i32;
    fn GdipSetPenLineCap197819(p: H, start: i32, end: i32, dash: i32) -> i32;
    fn GdipSetPenWidth(p: H, w: f32) -> i32;
    fn GdipSetPenColor(p: H, c: C) -> i32;
    fn GdipDrawLine(g: H, p: H, x: f32, y: f32, x2: f32, y2: f32) -> i32;
    fn GdipDeletePen(p: H) -> i32;
    fn GdipCreateFontFamilyFromName(s: *const u16, collection: H, f: &mut H) -> i32;
    fn GdipDeleteFontFamily(f: H) -> i32;
    fn GdipCreateFont(f: H, size: f32, style: i32, unit: i32, font: &mut H) -> i32;
    fn GdipDeleteFont(font: H) -> i32;
    fn GdipCreateStringFormat(flags: i32, lang: u16, f: &mut H) -> i32;
    fn GdipSetStringFormatAlign(f: H, a: i32) -> i32;
    fn GdipSetStringFormatLineAlign(f: H, a: i32) -> i32;
    fn GdipSetStringFormatTrimming(f: H, m: i32) -> i32;
    fn GdipDeleteStringFormat(f: H) -> i32;
    fn GdipMeasureString(
        g: H,
        s: *const u16,
        n: i32,
        f: H,
        r: &RectF,
        fmt: H,
        b: &mut RectF,
        nfit: *mut i32,
        lines: *mut i32,
    ) -> i32;
    fn GdipDrawString(g: H, s: *const u16, n: i32, font: H, r: &RectF, format: H, b: H) -> i32;
    fn GdipSaveImageToFile(i: H, s: *const u16, id: &Guid, params: H) -> i32;
}
#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(h: H) -> H;
    fn DeleteDC(h: H) -> i32;
    fn CreateDIBSection(
        dc: H,
        info: *const i32,
        usage: u32,
        bits: &mut *mut u8,
        section: H,
        offset: u32,
    ) -> H;
    fn SelectObject(dc: H, obj: H) -> H;
    fn DeleteObject(obj: H) -> i32;
}
pub fn init() -> bool {
    unsafe {
        let mut t = 0;
        GdiplusStartup(
            &mut t,
            &Startup {
                version: 1,
                callback: 0,
                thread: 0,
                codecs: 0,
            },
            0,
        ) == 0
    }
}
pub fn mix(a: C, b: C, k: f32) -> C {
    let channel =
        |n: u32| (((a >> n & 255) as f32 * (1. - k) + (b >> n & 255) as f32 * k) as u32) << n;
    0xff000000 | channel(16) | channel(8) | channel(0)
}
pub fn alpha(c: C, a: i32) -> C {
    (c & 0xffffff) | ((a.clamp(0, 255) as C) << 24)
}
pub struct Canvas {
    pub dc: H,
    bits: *mut u8,
    pub scale: f32,
    pub w: i32,
    pub h: i32,
    old: H,
    dib: H,
    img: H,
    g: H,
    b: H,
    path: H,
    pen: H,
    fmt: H,
    fonts: HashMap<(i32, usize), H>,
    families: [H; 3],
}
impl Canvas {
    pub fn new(lw: i32, lh: i32, k: f32) -> Self {
        unsafe {
            let (w, h) = (
                (lw as f32 * k).ceil().max(1.) as i32,
                (lh as f32 * k).ceil().max(1.) as i32,
            );
            let mut info = [0i32; 11];
            info[0] = 40;
            info[1] = w;
            info[2] = -h;
            info[3] = 0x200001;
            let dc = CreateCompatibleDC(0);
            let mut bits = null_mut();
            let dib = CreateDIBSection(dc, info.as_ptr(), 0, &mut bits, 0, 0);
            assert!(dib != 0 && !bits.is_null(), "DIB");
            let old = SelectObject(dc, dib);
            let (mut img, mut g, mut b, mut path, mut pen, mut fmt) = (0, 0, 0, 0, 0, 0);
            assert_eq!(
                GdipCreateBitmapFromScan0(w, h, w * 4, 0xe200b, bits, &mut img),
                0
            );
            GdipGetImageGraphicsContext(img, &mut g);
            GdipSetPageUnit(g, 2);
            // Request 8x8 edge coverage for paths and circular icons.
            if GdipSetSmoothingMode(g, 5) != 0 {
                GdipSetSmoothingMode(g, 4);
            }
            GdipSetPixelOffsetMode(g, 4);
            GdipSetTextRenderingHint(g, 3);
            GdipScaleWorldTransform(g, k, k, 0);
            GdipCreateSolidFill(0, &mut b);
            GdipCreatePath(0, &mut path);
            GdipCreatePen1(0, 1., 2, &mut pen);
            GdipSetPenLineCap197819(pen, 2, 2, 2);
            GdipCreateStringFormat(0x1000 | 0x4000, 0, &mut fmt);
            GdipSetStringFormatLineAlign(fmt, 1);
            GdipSetStringFormatTrimming(fmt, 3);
            let mut families = [0; 3];
            for (i, names) in [
                ["Segoe UI", "Arial"],
                ["Segoe UI Semibold", "Segoe UI"],
                ["Segoe Fluent Icons", "Segoe MDL2 Assets"],
            ]
            .iter()
            .enumerate()
            {
                for name in names {
                    if GdipCreateFontFamilyFromName(wide(name).as_ptr(), 0, &mut families[i]) == 0 {
                        break;
                    }
                }
            }
            Self {
                dc,
                bits,
                scale: k,
                w,
                h,
                old,
                dib,
                img,
                g,
                b,
                path,
                pen,
                fmt,
                fonts: HashMap::new(),
                families,
            }
        }
    }
    pub fn save(&self) -> u32 {
        unsafe {
            let mut s = 0;
            GdipSaveGraphics(self.g, &mut s);
            s
        }
    }
    pub fn restore(&self, s: u32) {
        unsafe {
            GdipRestoreGraphics(self.g, s);
        }
    }
    pub fn clip(&self, x: i32, y: i32, w: i32, h: i32) {
        unsafe {
            GdipSetClipRectI(self.g, x, y, w, h, 1);
        }
    }
    pub fn flush(&self) {
        unsafe {
            GdipFlush(self.g, 1);
        }
    }
    pub fn png(&self, path: &std::path::Path) -> bool {
        unsafe {
            self.flush();
            GdipSaveImageToFile(
                self.img,
                wide(&path.to_string_lossy()).as_ptr(),
                &Guid(
                    0x557cf406,
                    0x1a04,
                    0x11d3,
                    [0x9a, 0x73, 0, 0, 0xf8, 0x1e, 0xf3, 0x2e],
                ),
                0,
            ) == 0
        }
    }
    pub fn circle(&self, x: f32, y: f32, r: f32, c: C) {
        unsafe {
            GdipSetSolidFillColor(self.b, c);
            GdipFillEllipse(self.g, self.b, x - r, y - r, r * 2., r * 2.);
        }
    }
    pub fn poly(&self, p: &[[f32; 2]], c: C) {
        unsafe {
            GdipSetSolidFillColor(self.b, c);
            GdipFillPolygon(self.g, self.b, p.as_ptr(), p.len() as i32, 0);
        }
    }
    pub fn line(&self, x: f32, y: f32, x2: f32, y2: f32, w: f32, c: C) {
        unsafe {
            GdipSetPenWidth(self.pen, w);
            GdipSetPenColor(self.pen, c);
            GdipDrawLine(self.g, self.pen, x, y, x2, y2);
        }
    }
    pub fn card(&self, x: i32, y: i32, w: i32, h: i32, r: i32, c: C) {
        if w <= 0 || h <= 0 {
            return;
        }
        unsafe {
            GdipSetSolidFillColor(self.b, c);
            let d = (2 * r).min(w).min(h);
            if d <= 1 {
                if w == 1 || h == 1 {
                    crate::typography::on_grid(self.g, [x, y, w, h], |[x, y, w, h]| {
                        GdipFillRectangleI(self.g, self.b, x, y, w, h);
                    });
                } else {
                    GdipFillRectangleI(self.g, self.b, x, y, w, h);
                }
                return;
            }
            if w == h && d == w {
                GdipFillEllipse(self.g, self.b, x as f32, y as f32, w as f32, h as f32);
                return;
            }
            GdipResetPath(self.path);
            for (xx, yy, a) in [
                (x, y, 180.),
                (x + w - d, y, 270.),
                (x + w - d, y + h - d, 0.),
                (x, y + h - d, 90.),
            ] {
                GdipAddPathArcI(self.path, xx, yy, d, d, a, 90.);
            }
            GdipClosePathFigure(self.path);
            GdipFillPath(self.g, self.b, self.path);
        }
    }
    pub fn shadow(&self, x: i32, y: i32, w: i32, h: i32, r: i32) {
        for i in 1..=12 {
            self.card(
                x - i,
                y + 4 - i,
                w + 2 * i,
                h + 2 * i,
                r + i,
                alpha(0x170c28, 10 - i * 3 / 4),
            );
        }
    }
    pub fn measure(&mut self, s: &str, size: i32) -> i32 {
        if s.is_empty() {
            return 0;
        }
        if let Some(n) = crate::typography::measure(s, size, self.scale) {
            return n;
        }
        unsafe {
            let f = *self.fonts.entry((size, 0)).or_insert_with(|| {
                let mut font = 0;
                GdipCreateFont(self.families[0], size as f32, 0, 2, &mut font);
                font
            });
            let value = wide(s);
            let mut b = RectF(0., 0., 0., 0.);
            GdipSetStringFormatAlign(self.fmt, 0);
            GdipMeasureString(
                self.g,
                value.as_ptr(),
                value.len() as i32 - 1,
                f,
                &RectF(0., 0., 500000., 100.),
                self.fmt,
                &mut b,
                null_mut(),
                null_mut(),
            );
            (b.2 - size as f32 / 3.).round().max(0.) as i32
        }
    }
    pub fn text(
        &mut self,
        s: &str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        size: i32,
        c: C,
        face: usize,
        align: i32,
    ) {
        if s.is_empty() || w < 1 || h < 1 {
            return;
        }
        unsafe {
            if crate::typography::draw(
                self.g,
                self.bits,
                self.w,
                self.h,
                s,
                [x, y, w, h],
                size,
                c,
                face,
                align,
            ) {
                return;
            }
            let f = *self.fonts.entry((size, face)).or_insert_with(|| {
                let mut font = 0;
                GdipCreateFont(self.families[face], size as f32, 0, 2, &mut font);
                font
            });
            let pad = if align == 0 { size / 6 } else { 0 };
            let r = RectF((x - pad) as f32, y as f32, (w + pad) as f32, h as f32);
            let str = wide(s);
            GdipSetSolidFillColor(self.b, c);
            GdipSetStringFormatAlign(self.fmt, align);
            GdipDrawString(
                self.g,
                str.as_ptr(),
                str.len() as i32 - 1,
                f,
                &r,
                self.fmt,
                self.b,
            );
        }
    }
    pub fn glyph(&mut self, id: u32, x: i32, y: i32, sz: i32, c: C) {
        let s = char::from_u32(id).unwrap_or('?').to_string();
        self.text(&s, x - sz - 3, y - sz, sz * 2 + 6, 2 * sz, sz, c, 2, 1)
    }
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            for &font in self.fonts.values() {
                GdipDeleteFont(font);
            }
            for &f in &self.families {
                GdipDeleteFontFamily(f);
            }
            GdipDeleteStringFormat(self.fmt);
            GdipDeletePen(self.pen);
            GdipDeletePath(self.path);
            GdipDeleteBrush(self.b);
            GdipDeleteGraphics(self.g);
            GdipDisposeImage(self.img);
            SelectObject(self.dc, self.old);
            DeleteObject(self.dib);
            DeleteDC(self.dc);
        }
    }
}
#[test]
fn partial_redraw_clips_physical_pixels() {
    assert!(init());
    for k in [1., 1.25, 1.5, 2.] {
        let mut c = Canvas::new(240, 44, k);
        c.card(0, 0, 240, 44, 0, 0xff141414);
        let pixels = |c: &Canvas| {
            c.flush();
            unsafe { std::slice::from_raw_parts(c.bits.cast::<u32>(), (c.w * c.h) as usize) }
                .to_vec()
        };
        let before = pixels(&c);
        c.clip(32, 8, 64, 20);
        c.text(
            "Журнал изменений в настройках",
            0,
            0,
            240,
            44,
            15,
            0xfff3f3f3,
            0,
            0,
        );
        let after = pixels(&c);
        let mut solid = 0;
        for (i, (&x, &y)) in before.iter().zip(&after).enumerate() {
            if x == y {
                continue;
            }
            let (u, v) = ((i as i32 % c.w) as f32 / k, (i as i32 / c.w) as f32 / k);
            assert!(
                (32.0..96.0).contains(&u) && (8.0..28.0).contains(&v),
                "{k} {u} {v}"
            );
            assert_eq!(y & 255, (y >> 8) & 255);
            assert_eq!(y & 255, (y >> 16) & 255);
            if y & 255 > 180 {
                solid += 1;
            }
        }
        assert!(solid > 40, "{solid} solid pixels at {k}");
        assert_eq!(crate::typography::fallbacks(), 0);
    }
}
#[test]
fn separators_snap_to_whole_pixels() {
    assert!(init());
    for k in [0.85f32, 1., 1.25, 1.5, 2.] {
        let c = Canvas::new(44, 64, k);
        // Overscan the background: the outer canvas edge may itself be fractional.
        c.card(-1, -1, 46, 66, 0, 0xff000000);
        c.card(13, 4, 1, 52, 0, 0xffffffff);
        c.flush();
        let p = unsafe { std::slice::from_raw_parts(c.bits.cast::<u32>(), (c.w * c.h) as usize) };
        let row = &p[(c.w * 14) as usize..(c.w * 15) as usize];
        assert!(
            row.iter().all(|&v| v == 0xff000000 || v == 0xffffffff),
            "scale {k}: {row:x?}"
        );
        assert_eq!(
            row.iter().filter(|&&v| v == 0xffffffff).count(),
            k.round() as usize
        );
    }
}
