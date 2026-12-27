//! DirectWrite on the same premultiplied BGRA surface as the Win32 window.
//! Text is laid out and hinted in physical pixels. Coverage is grayscale so
//! that layered windows can be moved over any background without RGB halos.
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    ffi::c_void,
    rc::Rc,
};
use windows::{
    core::{implement, w, IUnknown, Result, PCWSTR},
    Win32::{
        Foundation::{BOOL, E_FAIL},
        Graphics::DirectWrite::*,
    },
};

#[link(name = "gdiplus")]
extern "system" {
    fn GdipGetClipBounds(graphics: isize, bounds: *mut f32) -> i32;
    fn GdipTransformPoints(
        graphics: isize,
        dst: i32,
        src: i32,
        points: *mut f32,
        count: i32,
    ) -> i32;
    fn GdipFlush(graphics: isize, intention: i32) -> i32;
    fn GdipSaveGraphics(g: isize, state: &mut u32) -> i32;
    fn GdipRestoreGraphics(g: isize, state: u32) -> i32;
    fn GdipResetWorldTransform(g: isize) -> i32;
}
struct Run {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    coverage: Vec<u8>,
}
struct Line {
    width: f32,
    height: f32,
    runs: Vec<Run>,
}
struct Target<'a> {
    renderer: &'a IDWriteTextRenderer,
    runs: RefCell<Vec<Run>>,
    symbol: bool,
}
#[implement(IDWriteTextRenderer)]
struct Sink(IDWriteFactory2);
impl IDWritePixelSnapping_Impl for Sink_Impl {
    fn IsPixelSnappingDisabled(&self, _: *const c_void) -> Result<BOOL> {
        Ok(BOOL(0))
    }
    fn GetCurrentTransform(&self, _: *const c_void, out: *mut DWRITE_MATRIX) -> Result<()> {
        unsafe {
            *out = DWRITE_MATRIX {
                m11: 1.,
                m22: 1.,
                ..Default::default()
            };
        }
        Ok(())
    }
    fn GetPixelsPerDip(&self, _: *const c_void) -> Result<f32> {
        Ok(1.)
    }
}
impl IDWriteTextRenderer_Impl for Sink_Impl {
    fn DrawGlyphRun(
        &self,
        ctx: *const c_void,
        x: f32,
        y: f32,
        mode: DWRITE_MEASURING_MODE,
        run: *const DWRITE_GLYPH_RUN,
        _: *const DWRITE_GLYPH_RUN_DESCRIPTION,
        _: Option<&IUnknown>,
    ) -> Result<()> {
        unsafe {
            if ctx.is_null() || run.is_null() {
                return Err(E_FAIL.into());
            }
            let t = &*ctx.cast::<Target>();
            let render = if t.symbol || (*run).fontEmSize > 21.0 {
                DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC
            } else {
                DWRITE_RENDERING_MODE_NATURAL
            };
            let glyphs = self.0.CreateGlyphRunAnalysis(
                run,
                None,
                render,
                mode,
                DWRITE_GRID_FIT_MODE_ENABLED,
                DWRITE_TEXT_ANTIALIAS_MODE_GRAYSCALE,
                x,
                y.round(),
            )?;
            let ty = DWRITE_TEXTURE_ALIASED_1x1;
            let r = glyphs.GetAlphaTextureBounds(ty)?;
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            if w <= 0 || h <= 0 {
                return Ok(());
            }
            if i64::from(w) * i64::from(h) > 8 * 1024 * 1024 {
                return Err(E_FAIL.into());
            }
            let mut coverage = vec![0; (w * h) as usize];
            glyphs.CreateAlphaTexture(ty, &r, &mut coverage)?;
            t.runs.borrow_mut().push(Run {
                x: r.left,
                y: r.top,
                w,
                h,
                coverage,
            });
            Ok(())
        }
    }
    fn DrawInlineObject(
        &self,
        ctx: *const c_void,
        x: f32,
        y: f32,
        obj: Option<&IDWriteInlineObject>,
        side: BOOL,
        rtl: BOOL,
        fx: Option<&IUnknown>,
    ) -> Result<()> {
        unsafe {
            if let Some(o) = obj {
                let t = &*ctx.cast::<Target>();
                o.Draw(Some(ctx), t.renderer, x, y, side, rtl, fx)?;
            }
        }
        Ok(())
    }
    fn DrawUnderline(
        &self,
        _: *const c_void,
        _: f32,
        _: f32,
        _: *const DWRITE_UNDERLINE,
        _: Option<&IUnknown>,
    ) -> Result<()> {
        Ok(())
    }
    fn DrawStrikethrough(
        &self,
        _: *const c_void,
        _: f32,
        _: f32,
        _: *const DWRITE_STRIKETHROUGH,
        _: Option<&IUnknown>,
    ) -> Result<()> {
        Ok(())
    }
}
#[derive(Hash, PartialEq, Eq)]
struct Key {
    text: String,
    px: i32,
    face: usize,
    width: i32,
}
struct Engine {
    factory: IDWriteFactory2,
    renderer: IDWriteTextRenderer,
    icon: PCWSTR,
    styles: HashMap<(i32, usize), IDWriteTextFormat>,
    masks: HashMap<Key, (Rc<Line>, u64, usize)>,
    bytes: usize,
    clock: u64,
    ink: [u8; 256],
    light: [u8; 256],
}
const LIMIT: usize = 2 * 1024 * 1024;
impl Engine {
    unsafe fn new() -> Result<Self> {
        let factory: IDWriteFactory2 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let renderer = Sink(factory.clone()).into();
        let mut families = None;
        factory.GetSystemFontCollection(&mut families, false)?;
        let fluent = w!("Segoe Fluent Icons");
        let mut found = BOOL(0);
        if let Some(f) = families {
            f.FindFamilyName(fluent, &mut 0, &mut found)?;
        }
        let icon = if found.as_bool() {
            fluent
        } else {
            w!("Segoe MDL2 Assets")
        };
        // The mask represents geometric coverage. Give thin strokes enough
        // contrast on light surfaces without outlining the letters.
        let curve = |gamma: f32| {
            std::array::from_fn(|n| ((n as f32 / 255.).powf(gamma) * 255.).round() as u8)
        };
        Ok(Self {
            factory,
            renderer,
            icon,
            styles: HashMap::new(),
            masks: HashMap::new(),
            bytes: 0,
            clock: 0,
            ink: curve(0.77),
            light: curve(0.92),
        })
    }
    unsafe fn layout(
        &mut self,
        s: &str,
        px: i32,
        face: usize,
        width: i32,
    ) -> Result<(IDWriteTextLayout, DWRITE_TEXT_METRICS)> {
        let style = (px, face);
        if !self.styles.contains_key(&style) {
            if self.styles.len() >= 96 {
                self.styles.clear();
            }
            let font = if face == 2 { self.icon } else { w!("Segoe UI") };
            let weight = if face == 1 {
                DWRITE_FONT_WEIGHT_SEMI_BOLD
            } else {
                DWRITE_FONT_WEIGHT_NORMAL
            };
            let format = self.factory.CreateTextFormat(
                font,
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                px as f32,
                w!("ru-ru"),
            )?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            if face != 2 {
                let sign = self.factory.CreateEllipsisTrimmingSign(&format)?;
                format.SetTrimming(
                    &DWRITE_TRIMMING {
                        granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                        ..Default::default()
                    },
                    &sign,
                )?;
            }
            self.styles.insert(style, format);
        }
        let text: Vec<u16> = s
            .encode_utf16()
            .map(|u| if matches!(u, 9 | 10 | 13) { 32 } else { u })
            .collect();
        let layout = self.factory.CreateTextLayout(
            &text,
            &self.styles[&style],
            width.max(1) as f32,
            (px * 3) as f32,
        )?;
        let mut metrics = DWRITE_TEXT_METRICS::default();
        layout.GetMetrics(&mut metrics)?;
        Ok((layout, metrics))
    }
    unsafe fn line(&mut self, key: Key) -> Result<Rc<Line>> {
        self.clock = self.clock.wrapping_add(1);
        if let Some((line, age, _)) = self.masks.get_mut(&key) {
            *age = self.clock;
            return Ok(line.clone());
        }
        let (layout, m) = self.layout(&key.text, key.px, key.face, key.width)?;
        let t = Target {
            renderer: &self.renderer,
            runs: RefCell::new(vec![]),
            symbol: key.face == 2,
        };
        layout.Draw(Some((&t as *const Target).cast()), &self.renderer, 0., 0.)?;
        let runs = t.runs.into_inner();
        if runs.is_empty() && m.width > 0. && !key.text.trim().is_empty() {
            return Err(E_FAIL.into());
        }
        let bytes =
            runs.iter().map(|r| r.coverage.len() + 64).sum::<usize>() + key.text.len() + 128;
        let line = Rc::new(Line {
            width: m.widthIncludingTrailingWhitespace,
            height: m.height,
            runs,
        });
        if bytes < LIMIT / 5 && key.text.len() < 768 {
            if self.bytes + bytes > LIMIT || self.masks.len() >= 1024 {
                let cutoff = self.clock.saturating_sub(self.masks.len() as u64 / 2);
                self.masks.retain(|_, (_, age, _)| *age > cutoff);
                self.bytes = self.masks.values().map(|v| v.2).sum();
            }
            if self.bytes + bytes <= LIMIT {
                self.bytes += bytes;
                self.masks.insert(key, (line.clone(), self.clock, bytes));
            }
        }
        Ok(line)
    }
}
thread_local! {
    static TEXT:RefCell<Option<Engine>>=RefCell::new(unsafe{Engine::new().ok()});
    static FALLBACKS:Cell<u64>=const{Cell::new(0)};
}
pub fn fallbacks() -> u64 {
    FALLBACKS.with(Cell::get)
}
fn pixels(size: i32, k: f32) -> i32 {
    ((size as f32 * k).round() as i32).clamp(1, 768)
}
pub fn measure(s: &str, size: i32, k: f32) -> Option<i32> {
    TEXT.with_borrow_mut(|e| {
        let (_, m) = unsafe { e.as_mut()?.layout(s, pixels(size, k), 0, 500000).ok()? };
        Some((m.widthIncludingTrailingWhitespace / k).round() as i32)
    })
}
fn over(dst: u32, src: u32, a: u32) -> u32 {
    if a == 255 {
        return 0xff000000 | src;
    }
    let back = 255 - a;
    let pair = |s, d| {
        let x = s * a + d * back + 0x00800080u32;
        ((x + ((x >> 8) & 0x00ff00ffu32)) >> 8) & 0x00ff00ffu32
    };
    pair(src & 0x00ff00ff, dst & 0x00ff00ff)
        | (pair(((src >> 8) & 255) | 0x00ff0000u32, (dst >> 8) & 0x00ff00ff) << 8)
}
// GDI+ PixelOffsetModeHalf puts pixel centres on integers in device
// space. DirectWrite uses pixel edges. Convert only geometry: the returned
// GDI+ clipping region already represents device-space edges.
const WORLD: i32 = 0;
const DEVICE: i32 = 2;
fn edge(v: f32) -> i32 {
    (v + 0.5).round() as i32
}
/// Draw one thin separator or raster icon aligned to the physical pixel grid.
/// # Safety
/// g is a live GDI+ graphics handle with an axis-aligned transform and
/// PixelOffsetModeHalf. The callback must draw synchronously on that handle.
pub unsafe fn on_grid(g: isize, rect: [i32; 4], paint: impl FnOnce([i32; 4])) {
    let [x, y, w, h] = rect;
    let mut pos = [x as f32, y as f32, (x + w) as f32, (y + h) as f32];
    let mut saved = 0;
    if GdipTransformPoints(g, DEVICE, WORLD, pos.as_mut_ptr(), 2) != 0
        || GdipSaveGraphics(g, &mut saved) != 0
    {
        paint(rect);
        return;
    }
    if GdipResetWorldTransform(g) == 0 {
        let [x, y, r, b] = pos;
        paint([
            edge(x),
            edge(y),
            ((r - x).round() as i32).max(1),
            ((b - y).round() as i32).max(1),
        ]);
    } else {
        paint(rect);
    }
    GdipRestoreGraphics(g, saved);
}
/// # Safety
/// The graphics handle and the top-down BGRA DIB must refer to the same live,
/// exclusively owned surface of exactly sw by sh pixels. The mapping is
/// translation plus positive uniform scale. No pointer escapes this call.
pub unsafe fn draw(
    g: isize,
    bits: *mut u8,
    sw: i32,
    sh: i32,
    s: &str,
    rect: [i32; 4],
    size: i32,
    color: u32,
    face: usize,
    align: i32,
) -> bool {
    let [x, y, w, h] = rect;
    let mut clip = [0f32; 4];
    if GdipGetClipBounds(g, clip.as_mut_ptr()) != 0 {
        return false;
    }
    let mut p = [
        x as f32,
        y as f32,
        (x + w) as f32,
        (y + h) as f32,
        clip[0],
        clip[1],
        clip[0] + clip[2],
        clip[1] + clip[3],
    ];
    if GdipTransformPoints(g, DEVICE, WORLD, p.as_mut_ptr(), 4) != 0 {
        return false;
    }
    // Remove sub-pixel floating point noise around half sizes, e.g.
    // a 15-pixel label at 150% must consistently round to 23 pixels.
    let k = (((p[2] - p[0]) / w as f32) * 10000.).round() / 10000.;
    if !(0.01..=16.).contains(&k) {
        return false;
    }
    let [x0, y0, x1, y1] = [p[0], p[1], p[2], p[3]].map(edge);
    let [l, t, r, b] = [p[4], p[5], p[6], p[7]].map(|v| v.round() as i32);
    let (l, t, r, b) = (
        l.max(x0).max(0),
        t.max(y0).max(0),
        r.min(x1).min(sw),
        b.min(y1).min(sh),
    );
    if r <= l || b <= t {
        return true;
    }
    let ok = TEXT
        .with_borrow_mut(|e| {
            let engine = e.as_mut()?;
            let key = Key {
                text: s.into(),
                px: pixels(size, k),
                face,
                width: x1 - x0,
            };
            let line = engine.line(key).ok()?;
            let extra = (x1 - x0) as f32 - line.width;
            let mut left = x0
                + match align {
                    1 => (extra / 2.).round() as i32,
                    2 => extra.round() as i32,
                    _ => 0,
                };
            let mut top = y0 + (((y1 - y0) as f32 - line.height) / 2.).round() as i32;
            if face == 2 && line.runs.len() == 1 {
                let glyph = &line.runs[0];
                left = (x0 + x1 - glyph.w) / 2 - glyph.x;
                top = (y0 + y1 - glyph.h) / 2 - glyph.y;
            }
            let bright =
                ((color >> 16) & 255) * 3 + ((color >> 8) & 255) * 6 + (color & 255) > 1380;
            let lut = if bright { &engine.light } else { &engine.ink };
            if GdipFlush(g, 1) != 0 {
                return None;
            }
            let buf = std::slice::from_raw_parts_mut(bits.cast::<u32>(), sw as usize * sh as usize);
            for run in &line.runs {
                let (x, y) = (left + run.x, top + run.y);
                let (a, z) = (x.max(l), (x + run.w).min(r));
                if a >= z {
                    continue;
                }
                for row in y.max(t)..(y + run.h).min(b) {
                    let src = ((row - y) * run.w + a - x) as usize;
                    let dst = row as usize * sw as usize + a as usize;
                    let len = (z - a) as usize;
                    for (d, &c) in buf[dst..dst + len]
                        .iter_mut()
                        .zip(&run.coverage[src..src + len])
                    {
                        if c != 0 {
                            let alpha = (lut[c as usize] as u32 * (color >> 24) + 127) / 255;
                            *d = over(*d, color, alpha);
                        }
                    }
                }
            }
            Some(())
        })
        .is_some();
    if !ok {
        FALLBACKS.with(|v| v.set(v.get() + 1));
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blend_is_premultiplied() {
        for a in 0..=255 {
            for color in [0x102044u32, 0x8ad6fe, 0xffffffff, 0xff341678] {
                for dst in [0u32, 0xff123456, 0x55201150, 0xfffefdfc] {
                    let value = over(dst, color, a);
                    for (i, shift) in [0, 8, 16, 24].into_iter().enumerate() {
                        let s = if i == 3 { 255 } else { (color >> shift) & 255 };
                        assert_eq!(
                            (value >> shift) & 255,
                            (s * a + ((dst >> shift) & 255) * (255 - a) + 127) / 255
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn real_glyphs() {
        let mut e = unsafe { Engine::new().unwrap() };
        for (txt, face, max) in [
            ("Яркость", 0, 130),
            ("Съешь ещё этих мягких булок", 1, 112),
            ("\u{e8b7}", 2, 48),
        ] {
            for px in [12, 14, 18, 21, 26] {
                let m = unsafe {
                    e.line(Key {
                        text: txt.to_owned(),
                        px,
                        face,
                        width: max,
                    })
                    .unwrap()
                };
                assert!(m.runs.iter().any(|v| v.coverage.iter().any(|&p| p > 126)));
                assert!(m
                    .runs
                    .iter()
                    .any(|v| v.coverage.iter().any(|&p| p > 0 && p < 255)));
                assert!(m.width <= max as f32 + 1.);
            }
        }
    }
}
