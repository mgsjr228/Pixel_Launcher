use crate::{wide, App};
use std::{
    cell::RefCell,
    ffi::{OsStr, OsString},
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
};
pub type H = isize;
pub const WAKE: u32 = 0x8041;
pub const PULSE: u32 = 0x8042;
#[repr(C)]
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub r: i32,
    pub b: i32,
}
impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self {
            x,
            y,
            r: x + w,
            b: y + h,
        }
    }
    pub fn w(self) -> i32 {
        self.r - self.x
    }
    pub fn h(self) -> i32 {
        self.b - self.y
    }
    pub fn has(self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.r && y >= self.y && y < self.b
    }
    pub fn scale(self, k: f32) -> Self {
        Self {
            x: (self.x as f32 * k).floor() as i32,
            y: (self.y as f32 * k).floor() as i32,
            r: (self.r as f32 * k).ceil() as i32,
            b: (self.b as f32 * k).ceil() as i32,
        }
    }
    pub fn pad(self, d: i32) -> Self {
        Self::new(self.x - d, self.y - d, self.w() + 2 * d, self.h() + 2 * d)
    }
    pub fn intersects(self, o: Rect) -> bool {
        self.r > o.x && o.r > self.x && self.b > o.y && o.b > self.y
    }
}
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Pt {
    x: i32,
    y: i32,
}
#[repr(C)]
struct Wc {
    style: u32,
    proc: unsafe extern "system" fn(H, u32, usize, H) -> H,
    cls: i32,
    wnd: i32,
    module: H,
    icon: H,
    cursor: H,
    brush: H,
    menu: H,
    name: *const u16,
}
#[repr(C)]
#[derive(Default)]
struct Msg {
    h: H,
    id: u32,
    wp: usize,
    lp: H,
    time: u32,
    p: Pt,
    private: u32,
}
#[repr(C)]
#[derive(Default)]
struct Paint {
    dc: H,
    erase: i32,
    r: Rect,
    restore: i32,
    inc: i32,
    pad: [u8; 32],
}
#[repr(C)]
struct Tracking {
    size: u32,
    flags: u32,
    h: H,
    t: u32,
}
#[link(name = "user32")]
extern "system" {
    fn RegisterClassW(c: &Wc) -> u16;
    fn CreateWindowExW(
        ex: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: H,
        menu: H,
        instance: H,
        param: H,
    ) -> H;
    fn DefWindowProcW(h: H, id: u32, wp: usize, lp: H) -> H;
    fn LoadIconW(m: H, name: usize) -> H;
    fn LoadCursorW(m: H, name: usize) -> H;
    fn GetMessageW(m: &mut Msg, h: H, lo: u32, hi: u32) -> i32;
    fn DispatchMessageW(m: &Msg) -> H;
    fn TranslateMessage(m: &Msg) -> i32;
    pub fn PostMessageW(h: H, id: u32, wp: usize, lp: H) -> i32;
    fn SetTimer(h: H, id: usize, ms: u32, cb: H) -> usize;
    fn KillTimer(h: H, id: usize) -> i32;
    fn PostQuitMessage(code: i32);
    fn DestroyWindow(h: H) -> i32;
    fn GetWindowRect(h: H, r: &mut Rect) -> i32;
    fn GetClientRect(h: H, r: &mut Rect) -> i32;
    fn ShowWindow(h: H, how: i32) -> i32;
    fn UpdateWindow(h: H) -> i32;
    fn GetDpiForWindow(h: H) -> u32;
    fn GetDpiForSystem() -> u32;
    fn GetSystemMetrics(i: i32) -> i32;
    fn SetWindowPos(h: H, z: H, x: i32, y: i32, w: i32, height: i32, flags: u32) -> i32;
    fn IsZoomed(h: H) -> i32;
    fn IsIconic(h: H) -> i32;
    fn ScreenToClient(h: H, p: &mut Pt) -> i32;
    fn TrackMouseEvent(t: &Tracking) -> i32;
    fn SetCapture(h: H) -> H;
    fn ReleaseCapture() -> i32;
    fn GetKeyState(vk: i32) -> i16;
    fn InvalidateRect(h: H, r: *const Rect, erase: i32) -> i32;
    fn BeginPaint(h: H, ps: &mut Paint) -> H;
    fn EndPaint(h: H, ps: &Paint) -> i32;
    fn SystemParametersInfoW(n: u32, arg: u32, out: *mut i32, flags: u32) -> i32;
    fn OpenClipboard(h: H) -> i32;
    fn CloseClipboard() -> i32;
    fn EmptyClipboard() -> i32;
    fn GetClipboardData(format: u32) -> H;
    fn SetClipboardData(format: u32, p: H) -> H;
    fn RegisterClipboardFormatW(s: *const u16) -> u32;
    pub fn GetClipboardSequenceNumber() -> u32;
}
#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(s: H) -> H;
    fn GetTickCount64() -> u64;
    fn GlobalAlloc(flags: u32, size: usize) -> H;
    fn GlobalLock(h: H) -> *mut u8;
    fn GlobalUnlock(h: H) -> i32;
    fn GlobalSize(h: H) -> usize;
    fn GlobalFree(h: H) -> H;
    fn FileTimeToLocalFileTime(a: &u64, b: &mut u64) -> i32;
    fn FileTimeToSystemTime(a: &u64, b: &mut [u16; 8]) -> i32;
}
#[link(name = "gdi32")]
extern "system" {
    fn BitBlt(dc: H, x: i32, y: i32, w: i32, h: i32, src: H, a: i32, b: i32, op: u32) -> i32;
}
#[link(name = "dwmapi")]
extern "system" {
    fn DwmGetColorizationColor(c: &mut u32, opaque: &mut i32) -> i32;
    fn DwmSetWindowAttribute(h: H, attr: u32, v: &i32, len: u32) -> i32;
    fn DwmExtendFrameIntoClientArea(h: H, m: &[i32; 4]) -> i32;
}
#[link(name = "shell32")]
extern "system" {
    fn DragAcceptFiles(h: H, enable: i32);
    fn DragFinish(h: H);
    fn DragQueryPoint(h: H, point: &mut Pt) -> i32;
    fn DragQueryFileW(h: H, i: u32, s: *mut u16, n: u32) -> u32;
    fn ShellExecuteW(h: H, cmd: H, file: *const u16, param: H, dir: *const u16, show: i32) -> H;
}
pub fn now() -> u64 {
    unsafe { GetTickCount64() }
}
pub fn wide_os(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain([0]).collect()
}
pub fn key(n: i32) -> bool {
    unsafe { GetKeyState(n) < 0 }
}
pub fn pos(lp: H) -> (i32, i32) {
    (lp as i16 as i32, (lp >> 16) as i16 as i32)
}
pub fn mouse_local(h: H, lp: H) -> (i32, i32) {
    let (x, y) = pos(lp);
    let mut p = Pt { x, y };
    unsafe {
        ScreenToClient(h, &mut p);
    }
    (p.x, p.y)
}
pub fn client(h: H) -> Rect {
    let mut r = Rect::default();
    unsafe {
        GetClientRect(h, &mut r);
    }
    r
}
pub fn zoomed(h: H) -> bool {
    unsafe { IsZoomed(h) != 0 }
}
pub fn motion() -> bool {
    unsafe {
        let mut v = 0;
        let mut hc = [16, 0, 0, 0];
        SystemParametersInfoW(0x42, 16, hc.as_mut_ptr(), 0);
        hc[1] & 1 == 0 && SystemParametersInfoW(0x1042, 0, &mut v, 0) != 0 && v != 0
    }
}
pub fn accent() -> u32 {
    let mut c = 0;
    unsafe {
        if DwmGetColorizationColor(&mut c, &mut 0) == 0 {
            0xff000000 | c
        } else {
            0xff558dee
        }
    }
}
pub fn date(ft: u64) -> String {
    unsafe {
        let mut t = 0;
        let mut d = [0; 8];
        if ft == 0
            || FileTimeToLocalFileTime(&ft, &mut t) == 0
            || FileTimeToSystemTime(&t, &mut d) == 0
        {
            return "—".into();
        }
        format!("{:02}.{:02}.{}   {:02}:{:02}", d[3], d[1], d[0], d[4], d[5])
    }
}
pub fn blit(dc: H, src: H, r: Rect) {
    unsafe {
        BitBlt(dc, r.x, r.y, r.w(), r.h(), src, r.x, r.y, 0xcc0020);
    }
}
pub fn redraw(h: H, r: Option<Rect>) {
    unsafe {
        InvalidateRect(h, r.as_ref().map_or(std::ptr::null(), |a| a as *const _), 0);
    }
}
pub fn post(h: H, msg: u32) {
    unsafe {
        PostMessageW(h, msg, 0, 0);
    }
}
pub fn timer(h: H, id: usize, ms: u32) {
    unsafe {
        if ms == 0 {
            KillTimer(h, id);
        } else {
            SetTimer(h, id, ms, 0);
        }
    }
}
pub fn system(h: H, cmd: usize) {
    unsafe {
        PostMessageW(h, 0x112, cmd, 0);
    }
}
pub fn capture(h: H, on: bool) {
    unsafe {
        if on {
            SetCapture(h);
        } else {
            ReleaseCapture();
        }
    }
}
pub fn shell(h: H, p: &Path) -> bool {
    unsafe {
        let wd = wide_os(p.parent().unwrap_or(Path::new("")).as_os_str());
        ShellExecuteW(h, 0, wide_os(p.as_os_str()).as_ptr(), 0, wd.as_ptr(), 1) > 32
    }
}
unsafe fn drop_files(data: H) -> Vec<PathBuf> {
    let count = DragQueryFileW(data, u32::MAX, std::ptr::null_mut(), 0);
    if count > 100000 {
        return vec![];
    }
    (0..count)
        .filter_map(|i| {
            let len = DragQueryFileW(data, i, std::ptr::null_mut(), 0);
            if len == 0 || len > 32767 {
                return None;
            }
            let mut buf = vec![0; len as usize + 1];
            let n = DragQueryFileW(data, i, buf.as_mut_ptr(), len + 1) as usize;
            let path = PathBuf::from(OsString::from_wide(&buf[..n]));
            (path.is_absolute() && path.file_name().is_some()).then_some(path)
        })
        .collect()
}
pub fn drop_point(data: H) -> (i32, i32) {
    let mut p = Pt { x: 0, y: 0 };
    unsafe {
        DragQueryPoint(data, &mut p);
    }
    (p.x, p.y)
}
pub fn dropped(data: H) -> Vec<PathBuf> {
    unsafe {
        let files = drop_files(data);
        DragFinish(data);
        files
    }
}
unsafe fn put(fmt: u32, b: &[u8]) -> bool {
    let h = GlobalAlloc(0x42, b.len());
    if h == 0 {
        return false;
    }
    let v = GlobalLock(h);
    if !v.is_null() {
        v.copy_from_nonoverlapping(b.as_ptr(), b.len());
        GlobalUnlock(h);
        if SetClipboardData(fmt, h) != 0 {
            return true;
        }
    }
    GlobalFree(h);
    false
}
unsafe fn effect() -> u32 {
    RegisterClipboardFormatW(wide("Preferred DropEffect").as_ptr())
}
fn drop_bytes(paths: &[PathBuf]) -> Vec<u8> {
    let mut b = Vec::from(
        [20u32, 0, 0, 0, 1]
            .map(u32::to_le_bytes)
            .concat()
            .as_slice(),
    );
    for path in paths {
        for u in wide_os(path.as_os_str()) {
            b.extend(u.to_le_bytes());
        }
    }
    b.extend([0, 0]);
    b
}
unsafe fn object(
    paths: &[PathBuf],
) -> windows::core::Result<windows::Win32::System::Com::IDataObject> {
    use windows::Win32::{Foundation::HGLOBAL, System::Com::*, UI::Shell::SHCreateDataObject};
    let data: IDataObject = SHCreateDataObject(None, None, None)?;
    let bytes = drop_bytes(paths);
    let block = GlobalAlloc(0x42, bytes.len());
    if block == 0 {
        return Err(windows::core::Error::from_win32());
    }
    let ptr = GlobalLock(block);
    if ptr.is_null() {
        let err = windows::core::Error::from_win32();
        GlobalFree(block);
        return Err(err);
    }
    ptr.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
    GlobalUnlock(block);
    let format = FORMATETC {
        cfFormat: 15,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as _,
    };
    let medium = STGMEDIUM {
        tymed: format.tymed,
        u: STGMEDIUM_0 {
            hGlobal: HGLOBAL(block as _),
        },
        ..Default::default()
    };
    if let Err(e) = data.SetData(&format, &medium, true) {
        GlobalFree(block);
        return Err(e);
    }
    Ok(data)
}
unsafe fn drag_out(h: H, paths: &[PathBuf]) -> bool {
    use windows::Win32::{Foundation::HWND, System::Ole::*, UI::Shell::SHDoDragDrop};
    if OleInitialize(None).is_err() {
        return false;
    }
    let ok = object(paths)
        .and_then(|data| SHDoDragDrop(HWND(h as _), &data, None, DROPEFFECT_COPY))
        .is_ok();
    OleUninitialize();
    ok
}
pub fn copy_files(h: H, paths: &[PathBuf], cut: bool) -> bool {
    unsafe {
        if paths.is_empty() {
            return false;
        }
        let b = drop_bytes(paths);

        if OpenClipboard(h) == 0 {
            return false;
        }
        let ok = EmptyClipboard() != 0
            && put(15, &b)
            && put(effect(), &[if cut { 2 } else { 1 }, 0, 0, 0]);
        CloseClipboard();
        ok
    }
}
pub fn read_files(h: H) -> (Vec<PathBuf>, bool, u32) {
    unsafe {
        if OpenClipboard(h) == 0 {
            return Default::default();
        }
        let d = GetClipboardData(15);
        let paths = if d != 0 { drop_files(d) } else { vec![] };
        let v = GetClipboardData(effect());
        let mut cut = false;
        if v != 0 && GlobalSize(v) >= 4 {
            let p = GlobalLock(v);
            if !p.is_null() {
                cut = *p == 2;
                GlobalUnlock(v);
            }
        }
        let seq = GetClipboardSequenceNumber();
        CloseClipboard();
        (paths, cut, seq)
    }
}
pub fn clear_cut(h: H, seq: u32) {
    unsafe {
        if seq != 0 && OpenClipboard(h) != 0 {
            if seq == GetClipboardSequenceNumber() {
                EmptyClipboard();
            }
            CloseClipboard();
        }
    }
}
pub fn copy_text(h: H, s: &str) {
    unsafe {
        if OpenClipboard(h) != 0 {
            EmptyClipboard();
            put(
                13,
                &wide(s)
                    .iter()
                    .flat_map(|u| u.to_le_bytes())
                    .collect::<Vec<_>>(),
            );
            CloseClipboard();
        }
    }
}
pub fn paste_text(h: H) -> String {
    unsafe {
        if OpenClipboard(h) == 0 {
            return String::new();
        }
        let d = GetClipboardData(13);
        let mut s = String::new();
        if d != 0 {
            let ptr = GlobalLock(d);
            if !ptr.is_null() {
                let data =
                    std::slice::from_raw_parts(ptr.cast::<u16>(), (GlobalSize(d) / 2).min(32768));
                s = String::from_utf16_lossy(data.split(|&u| u == 0).next().unwrap_or_default());
                GlobalUnlock(d);
            }
        }
        CloseClipboard();
        s
    }
}
thread_local! {static STATE:RefCell<Option<App>>=const{RefCell::new(None)};}
fn with_app(f: impl FnOnce(&mut App)) {
    STATE.with(|s| {
        if let Ok(mut g) = s.try_borrow_mut() {
            if let Some(a) = g.as_mut() {
                f(a);
            }
        }
    })
}
unsafe extern "system" fn proc(h: H, msg: u32, wp: usize, lp: H) -> H {
    let dpi = || GetDpiForWindow(h).max(96) as f32 / 96.;
    match msg {
        0x83 => {
            if wp != 0 && zoomed(h) {
                let r = &mut *(lp as *mut Rect);
                *r = r.pad(-((8. * dpi()).round() as i32));
            }
            return 0;
        }
        0x84 => {
            let (x, y) = pos(lp);
            let mut b = Rect::default();
            GetWindowRect(h, &mut b);
            let k = dpi();
            if !zoomed(h) {
                let m = (6. * k) as i32;
                let hit = match (x < b.x + m, x >= b.r - m, y < b.y + m, y >= b.b - m) {
                    (true, _, true, _) => 13,
                    (_, true, true, _) => 14,
                    (true, _, _, true) => 16,
                    (_, true, _, true) => 17,
                    (true, _, _, _) => 10,
                    (_, true, _, _) => 11,
                    (_, _, true, _) => 12,
                    (_, _, _, true) => 15,
                    _ => 0,
                };
                if hit > 0 {
                    return hit;
                }
            }
            let mut p = Pt { x, y };
            ScreenToClient(h, &mut p);
            if p.y < (52. * k) as i32 {
                let mut caption = true;
                with_app(|a| caption = a.is_caption(p.x, p.y));
                if caption {
                    return 2;
                }
            }
            return 1;
        }
        0x24 => {
            let mm = std::slice::from_raw_parts_mut(lp as *mut Pt, 5);
            mm[3] = Pt {
                x: (510. * dpi()) as i32,
                y: (365. * dpi()) as i32,
            };
            return 0;
        }
        0x2e0 => {
            let r = *(lp as *const Rect);
            SetWindowPos(h, 0, r.x, r.y, r.w(), r.h(), 0x14);
            with_app(|a| a.resize(client(h), dpi()));
            return 0;
        }
        5 => {
            if IsIconic(h) == 0 {
                with_app(|a| a.resize(client(h), dpi()));
            }
            return 0;
        }
        0x8322 => {
            let mut paths = vec![];
            with_app(|a| paths = std::mem::take(&mut a.external));
            if !paths.is_empty() && key(1) && !drag_out(h, &paths) {
                with_app(|a| a.toast("Не удалось начать перетаскивание"));
            }
            return 0;
        }
        0x8323 => {
            with_app(|a| a.sync_preferences());
            return 0;
        }
        0x8321 => {
            with_app(|a| a.desktop_theme());
            return 0;
        }
        0x14 => return 1,
        0xf => {
            let mut p = Paint::default();
            BeginPaint(h, &mut p);
            with_app(|a| {
                let r = if a.test.is_some() && p.r.w() == 0 {
                    client(h)
                } else {
                    p.r
                };
                a.paint(p.dc, r);
            });
            EndPaint(h, &p);
            return 0;
        }
        0x200 => {
            TrackMouseEvent(&Tracking {
                size: 24,
                flags: 2,
                h,
                t: 0,
            });
        }
        0x4a => {
            let Some(data) = crate::routes::decode(lp) else {
                return 0;
            };
            let mut ok = false;
            with_app(|a| ok = a.adopt(data));
            return ok as H;
        }
        0x312 if wp == 84 => {
            crate::routes::raise(h);
            with_app(|a| {
                if a.modal.is_none() && !a.editing() {
                    a.new_tab(None);
                }
            });
            return 0;
        }
        0x219 if wp == 0x8000 || wp == 0x8004 => {
            with_app(|a| {
                a.disks.clear();
                crate::data::places(a.readers.tx.clone(), h);
            });
            return 0;
        }
        0x10 => {
            let mut ok = true;
            with_app(|a| ok = a.can_close());
            if ok {
                DestroyWindow(h);
            }
            return 0;
        }
        2 => {
            PostQuitMessage(0);
            return 0;
        }
        _ => {}
    }
    if msg == 0x113 && wp == 7 {
        with_app(|a| {
            if a.testing && a.work.is_none() {
                post(h, 0x10);
            }
        });
        return 0;
    }
    if matches!(
        msg,
        WAKE | PULSE | 0x113 | 0x200
            ..=0x20e | 0x2a3 | 0x215 | 0x100 | 0x102 | 0x233 | 0x1a | 0x320 | 7 | 8
    ) || (msg == 0x104 && matches!(wp, 13 | 37 | 38 | 39 | 68))
    {
        with_app(|a| {
            a.event(msg, wp, lp);
            a.refresh_if_ready();
        });
        if msg == PULSE || msg == 0x113 && wp == 3 {
            UpdateWindow(h);
        }
        return 0;
    }
    DefWindowProcW(h, msg, wp, lp)
}
pub fn run(
    launch: crate::routes::Launch,
    test: Option<crate::bench::Bench>,
    start: std::time::Instant,
) {
    unsafe {
        let module = GetModuleHandleW(0);
        let class = wide(if test.is_some() {
            "PixelFiles.Tests.2"
        } else {
            crate::routes::CLASS
        });
        let wc = Wc {
            style: 8,
            proc,
            cls: 0,
            wnd: 0,
            module,
            icon: LoadIconW(module, 2),
            cursor: LoadCursorW(0, 32512),
            brush: 0,
            menu: 0,
            name: class.as_ptr(),
        };
        assert_ne!(RegisterClassW(&wc), 0);
        let k = GetDpiForSystem() as f32 / 96.;
        let (sw, sh) = (GetSystemMetrics(0), GetSystemMetrics(1));
        let (w, ht) = (
            ((1100. * k) as i32).min(sw - 32),
            ((720. * k) as i32).min(sh - 80),
        );
        let testing = test.is_some() || cfg!(feature = "qa");
        let h = CreateWindowExW(
            if test.is_some() { 0x08000080 } else { 0 },
            class.as_ptr(),
            wide("Pixel Files").as_ptr(),
            0xcf0000,
            if testing { -16000 } else { (sw - w) / 2 },
            if testing { -16000 } else { (sh - ht) / 2 },
            w,
            ht,
            0,
            0,
            module,
            0,
        );
        assert_ne!(h, 0);
        DwmSetWindowAttribute(h, 33, &2, 4);
        DwmExtendFrameIntoClientArea(h, &[0, 0, 1, 0]);
        DragAcceptFiles(h, 1);
        let mut app = App::new(
            h,
            client(h),
            GetDpiForWindow(h) as f32 / 96.,
            launch.path,
            test,
            start,
        );
        app.reveal = launch.select;
        if launch.settings {
            app.settings_tab = 2;
            app.settings();
        }
        #[cfg(feature = "qa")]
        if app.test.is_none() {
            crate::routes::title(h, app.current().path.as_deref());
        }
        STATE.with_borrow_mut(|v| *v = Some(app));
        ShowWindow(h, if testing { 8 } else { 1 });
        if testing {
            SetWindowPos(h, 1, -16000, -16000, 0, 0, 0x11);
            ShowWindow(h, 8);
            timer(h, 7, if cfg!(feature = "qa") { 18000 } else { 120000 });
            #[cfg(feature = "qa")]
            if std::env::var_os("PIXEL_CHECK_DOCK").is_some() {
                let dir = std::env::current_exe()
                    .unwrap()
                    .parent()
                    .unwrap()
                    .to_owned();
                let _ = crate::routes::pin(h, &dir);
            }
        }
        UpdateWindow(h);
        let mut m = Msg::default();
        while GetMessageW(&mut m, 0, 0, 0) > 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        STATE.with_borrow_mut(|v| *v = None);
    }
}
#[cfg(test)]
mod drag_tests {
    use super::*;
    #[test]
    fn ole_pack() {
        use windows::Win32::System::{Com::*, Ole::*};
        unsafe {
            OleInitialize(None).unwrap();
            let paths = vec![
                PathBuf::from(r"C:\Новый 🦀.txt"),
                PathBuf::from(r"C:\Два.bmp"),
            ];
            let data = object(&paths).unwrap();
            let format = FORMATETC {
                cfFormat: 15,
                ptd: std::ptr::null_mut(),
                dwAspect: DVASPECT_CONTENT.0,
                lindex: -1,
                tymed: TYMED_HGLOBAL.0 as _,
            };
            let mut medium = data.GetData(&format).unwrap();
            assert_eq!(drop_files(medium.u.hGlobal.0 as isize), paths);
            ReleaseStgMedium(&mut medium);
            drop(data);
            OleUninitialize();
        }
    }
}
