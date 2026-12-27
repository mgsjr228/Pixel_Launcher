//! Hardware-independent premultiplied BGRA surfaces. The desktop stays transparent.
use crate::{config::Config, wide};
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
    fn GdipSetInterpolationMode(g: H, mode: i32) -> i32;
    fn GdipSetPixelOffsetMode(g: H, mode: i32) -> i32;
    fn GdipSetPageUnit(g: H, unit: i32) -> i32;
    fn GdipScaleWorldTransform(g: H, x: f32, y: f32, order: i32) -> i32;
    fn GdipTranslateWorldTransform(g: H, x: f32, y: f32, order: i32) -> i32;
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
    fn GdipCreateLineBrush(
        p1: *const [f32; 2],
        p2: *const [f32; 2],
        c1: C,
        c2: C,
        wrap: i32,
        b: &mut H,
    ) -> i32;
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
    fn GdipDrawString(g: H, s: *const u16, n: i32, font: H, r: &RectF, format: H, b: H) -> i32;
    fn GdipDrawImageRectI(g: H, i: H, x: i32, y: i32, w: i32, h: i32) -> i32;
    fn GdipCreateBitmapFromStream(stream: H, image: &mut H) -> i32;
    fn GdipBitmapGetPixel(img: H, x: i32, y: i32, color: &mut u32) -> i32;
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
#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: C,
    pub mid: C,
    pub tile: C,
    pub chip: C,
    pub ink: C,
    pub text: C,
    pub faint: C,
    pub dim: C,
    pub ac: C,
    pub bar: C,
    pub dock: C,
    pub circles: [C; 5],
    pub shadow: bool,
}
impl Palette {
    pub fn new(p: &Config) -> Self {
        let a = p.accent;
        let t = if (a >> 16 & 255) * 3 + (a >> 8 & 255) * 6 + (a & 255) < 1500 {
            mix(a, 0xffffff, 0.53)
        } else {
            a
        };
        let ink = mix(0x020a11, a, 0.18);
        let l = p.p("Theme") == 2;
        let night = p.p("Theme") == 1;
        let bg = if l {
            mix(0xffffff, t, 0.18)
        } else if night {
            0xff0c1014
        } else {
            mix(0x10202e, a, 0.087)
        };
        let band = if l {
            mix(0xffffff, t, 0.23)
        } else if night {
            0xff12191e
        } else {
            mix(0x10293a, a, 0.126)
        };
        let tile = if l {
            mix(0xffffff, t, 0.45)
        } else if night {
            0xff1c242b
        } else {
            mix(0x081c2e, a, 0.078)
        };
        let text = if l { 0xff112230 } else { 0xfff3f8fd };
        let op = (p.p("Opacity") * 255 + 50) / 100;
        Self {
            bg,
            mid: mix(bg, t, 0.11),
            tile,
            chip: mix(ink, t, 0.25),
            ink,
            text,
            faint: mix(text, bg, 0.23),
            dim: mix(bg, text, 0.32),
            ac: if l { mix(t, ink, 0.14) } else { t },
            bar: alpha(bg, op),
            dock: alpha(band, op),
            circles: [
                t,
                mix(t, 0xffffff, 0.23),
                mix(t, 0xe6d6ff, 0.4),
                mix(t, 0xffffff, 0.32),
                mix(t, 0xffffff, 0.07),
            ],
            shadow: p.on("Shadow"),
        }
    }
}
pub struct Image(H, pub bool, pub usize);
#[link(name = "shlwapi")]
extern "system" {
    fn SHCreateMemStream(data: *const u8, size: u32) -> *mut std::ffi::c_void;
}
impl Image {
    pub fn cover(data: &[u8]) -> Option<(Self, C)> {
        if data.is_empty() {
            return None;
        }
        use windows::core::{IUnknown, Interface};
        unsafe {
            let stream = SHCreateMemStream(data.as_ptr(), data.len() as u32);
            if stream.is_null() {
                return None;
            }
            let _keep = IUnknown::from_raw(stream);
            let (mut img, mut dst, mut g) = (0, 0, 0);
            if GdipCreateBitmapFromStream(stream as H, &mut img) != 0 {
                return None;
            }
            GdipCreateBitmapFromScan0(256, 256, 0, 0xe200b, null_mut(), &mut dst);
            GdipGetImageGraphicsContext(dst, &mut g);
            GdipSetInterpolationMode(g, 7);
            GdipSetPixelOffsetMode(g, 4);
            GdipDrawImageRectI(g, img, 0, 0, 256, 256);
            GdipDeleteGraphics(g);
            GdipDisposeImage(img);
            let (mut r, mut green, mut b) = (0, 0, 0);
            for y in 0..10 {
                for x in 0..10 {
                    let mut c = 0;
                    GdipBitmapGetPixel(dst, (x * 256 + 128) / 10, (y * 256 + 128) / 10, &mut c);
                    r += c >> 16 & 255;
                    green += c >> 8 & 255;
                    b += c & 255;
                }
            }
            let color = 0xff000000
                | ((201 + 54 * r / 25500) << 16)
                | ((169 + 65 * green / 25500) << 8)
                | (153 + 88 * b / 25500);
            Some((Self(dst, false, 256 * 256 * 4), color))
        }
    }

    pub fn pixels(w: i32, h: i32, p: &mut [u8]) -> Option<Self> {
        if w < 1 || h < 1 || p.len() < (w * h * 4) as usize {
            return None;
        }
        let mut src = 0;
        let mut dst = 0;
        let mut g = 0;
        unsafe {
            if GdipCreateBitmapFromScan0(w, h, w * 4, 0xe200b, p.as_mut_ptr(), &mut src) != 0 {
                return None;
            }
            GdipCreateBitmapFromScan0(w, h, 0, 0xe200b, null_mut(), &mut dst);
            GdipGetImageGraphicsContext(dst, &mut g);
            GdipSetInterpolationMode(g, 5);
            GdipSetPixelOffsetMode(g, 4);
            GdipDrawImageRectI(g, src, 0, 0, w, h);
            GdipDeleteGraphics(g);
            GdipDisposeImage(src);
            let mut opaque = 0;
            let mut white = 0;
            for pixel in p.chunks_exact(4) {
                if pixel[3] >= 190 {
                    opaque += 1;
                    if pixel[0] > 185 && pixel[1] > 185 && pixel[2] > 185 {
                        white += 1;
                    }
                }
            }
            (dst != 0).then_some(Self(
                dst,
                opaque > 0 && white * 100 > 84 * opaque,
                (w * h * 4) as usize,
            ))
        }
    }
}
impl Drop for Image {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe {
                GdipDisposeImage(self.0);
            }
        }
    }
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
            GdipSetInterpolationMode(g, 7);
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
    pub fn copy_pixels(&mut self, source: &Canvas) {
        assert_eq!((self.w, self.h), (source.w, source.h));
        self.flush();
        source.flush();
        unsafe {
            std::ptr::copy_nonoverlapping(
                source.bits,
                self.bits,
                self.w as usize * self.h as usize * 4,
            );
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
    pub fn shift(&self, x: i32, y: i32, k: f32) {
        unsafe {
            GdipTranslateWorldTransform(self.g, x as f32, y as f32, 0);
            GdipScaleWorldTransform(self.g, k, k, 0);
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
    // Top-down, 32-bit premultiplied BGRA. The Start panel has an opaque,
    // uniform interior. Clear that band without repainting the panel or shadow.
    pub fn clear_band(&mut self, left: i32, top: i32, right: i32, bottom: i32, color: C) {
        debug_assert_eq!(color >> 24, 255);
        self.flush();
        let px = |x: i32| (x as f32 * self.scale).round() as i32;
        let x = px(left).clamp(0, self.w);
        let end = px(right).clamp(x, self.w);
        let y = px(top).clamp(0, self.h);
        let last = px(bottom).clamp(y, self.h);
        let stride = self.w as usize;
        // DIB sections are DWORD aligned. No GDI/GDI+ calls while borrowed.
        let bits = unsafe {
            std::slice::from_raw_parts_mut(self.bits.cast::<u32>(), stride * self.h as usize)
        };
        for row in bits
            .chunks_exact_mut(stride)
            .take(last as usize)
            .skip(y as usize)
        {
            row[x as usize..end as usize].fill(color);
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
    pub fn image(&self, i: &Image, x: i32, y: i32, w: i32, h: i32) {
        unsafe {
            pixel_files::typography::on_grid(self.g, [x, y, w, h], |[x, y, w, h]| {
                GdipDrawImageRectI(self.g, i.0, x, y, w, h);
            });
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
                    pixel_files::typography::on_grid(self.g, [x, y, w, h], |[x, y, w, h]| {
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
    pub fn sheet(&self, x: i32, y: i32, w: i32, h: i32, rt: i32, rb: i32, c: C, wash: C) {
        unsafe {
            let a = rt * 2;
            let b = rb * 2;
            GdipSetSolidFillColor(self.b, c);
            GdipResetPath(self.path);
            for (xx, yy, d, deg) in [
                (x, y, a, 180.),
                (x + w - a, y, a, 270.),
                (x + w - b, y + h - b, b, 0.),
                (x, y + h - b, b, 90.),
            ] {
                GdipAddPathArcI(self.path, xx, yy, d, d, deg, 90.);
            }
            GdipClosePathFigure(self.path);
            let mut line = 0;
            if GdipCreateLineBrush(
                &[x as f32 + 0.017 * w as f32, y as f32],
                &[x as f32, (y + h) as f32],
                wash,
                c,
                2,
                &mut line,
            ) == 0
            {
                GdipFillPath(self.g, line, self.path);
                GdipDeleteBrush(line);
            } else {
                GdipFillPath(self.g, self.b, self.path);
            }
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
            if pixel_files::typography::draw(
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
    pub fn logo(&self, x: i32, y: i32, d: i32, t: Palette) {
        let r = d as f32;
        self.circle(x as f32, y as f32, r * 0.49, t.ac);
        for i in -1..=1 {
            for j in -1..=1 {
                self.circle(
                    x as f32 + i as f32 * r * 0.151,
                    y as f32 + j as f32 * r * 0.151,
                    r * 0.042,
                    t.ink,
                );
            }
        }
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
