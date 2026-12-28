use super::{paint::Canvas, wide};
use std::{cell::RefCell, collections::VecDeque, mem::size_of};
pub type H = isize;
#[derive(Default, Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct Rect {
    pub l: i32,
    pub t: i32,
    pub r: i32,
    pub b: i32,
}
impl Rect {
    pub fn w(self) -> i32 {
        self.r - self.l
    }
    pub fn h(self) -> i32 {
        self.b - self.t
    }
    pub fn has(self, x: i32, y: i32) -> bool {
        x >= self.l && x < self.r && y >= self.t && y < self.b
    }
}
#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct Pt {
    pub x: i32,
    pub y: i32,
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
#[derive(Default, Clone, Copy)]
pub struct Monitor {
    size: u32,
    pub bounds: Rect,
    pub work: Rect,
    flags: u32,
    name: [u16; 32],
}
impl Monitor {
    pub fn name(&self) -> String {
        from_buf(&self.name)
    }
}
#[repr(C)]
#[derive(Default)]
pub struct Date {
    pub year: u16,
    pub month: u16,
    pub dow: u16,
    pub day: u16,
    pub hour: u16,
    pub min: u16,
    pub sec: u16,
    ms: u16,
}
#[repr(C)]
#[derive(Default)]
pub struct Power {
    pub ac: u8,
    flag: u8,
    pub percent: u8,
    saver: u8,
    life: u32,
    full: u32,
}
#[link(name = "user32")]
extern "system" {
    fn RegisterClassW(c: &Wc) -> u16;
    pub(crate) fn CreateWindowExW(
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
    fn SetTimer(h: H, id: usize, ms: u32, cb: H) -> usize;
    pub fn ShowWindow(h: H, how: i32) -> i32;
    pub fn ShowWindowAsync(h: H, how: i32) -> i32;
    pub fn SetForegroundWindow(h: H) -> i32;
    pub fn GetForegroundWindow() -> H;
    pub fn SetFocus(h: H) -> H;
    pub fn GetWindowThreadProcessId(h: H, pid: *mut u32) -> u32;
    pub fn GetKeyboardLayout(id: u32) -> H;
    pub fn GetShellWindow() -> H;
    pub fn FindWindowExW(parent: H, after: H, class: *const u16, title: *const u16) -> H;
    pub fn GetClassNameW(h: H, b: *mut u16, n: i32) -> i32;
    pub fn GetWindowRect(h: H, r: *mut Rect) -> i32;
    pub fn IsWindowVisible(h: H) -> i32;
    pub fn IsIconic(h: H) -> i32;
    pub fn IsZoomed(h: H) -> i32;
    pub fn SetWindowPos(h: H, z: H, x: i32, y: i32, w: i32, height: i32, flags: u32) -> i32;
    fn GetCursorPos(p: &mut Pt) -> i32;
    pub fn SetCapture(h: H) -> H;
    pub fn ReleaseCapture() -> i32;
    pub fn GetAsyncKeyState(k: i32) -> i16;
    fn GetDpiForSystem() -> u32;
    pub fn EnumDisplayMonitors(
        dc: H,
        clip: H,
        cb: unsafe extern "system" fn(H, H, *mut Rect, H) -> i32,
        data: H,
    ) -> i32;
    pub fn GetMonitorInfoW(h: H, m: &mut Monitor) -> i32;
    pub fn MonitorFromWindow(h: H, flags: u32) -> H;
    fn UpdateLayeredWindow(
        h: H,
        dc: H,
        pos: &Pt,
        size: &Pt,
        src: H,
        origin: &Pt,
        key: u32,
        blend: &[u8; 4],
        flags: u32,
    ) -> i32;
    pub fn SystemParametersInfoW(
        action: u32,
        param: u32,
        data: *mut std::ffi::c_void,
        flags: u32,
    ) -> i32;
    fn MessageBoxW(h: H, text: *const u16, title: *const u16, mode: u32) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    pub fn GetModuleHandleW(name: H) -> H;
    pub fn GetLastError() -> u32;
    pub fn GetLocalTime(d: &mut Date);
    pub fn GetSystemPowerStatus(d: &mut Power) -> i32;
    pub fn OpenProcess(access: u32, inherit: i32, id: u32) -> H;
    pub fn QueryFullProcessImageNameW(h: H, flags: u32, name: *mut u16, size: &mut u32) -> i32;
    pub fn GetApplicationUserModelId(h: H, size: &mut u32, name: *mut u16) -> i32;
    pub fn CloseHandle(h: H) -> i32;
    pub fn CreateMutexW(attr: H, owned: i32, name: *const u16) -> H;
    pub fn CreateEventW(attr: H, manual: i32, state: i32, name: *const u16) -> H;
    pub fn SetEvent(e: H) -> i32;
    pub fn WaitForSingleObject(h: H, ms: u32) -> u32;
    pub fn GetTickCount64() -> u64;
}
#[link(name = "dwmapi")]
extern "system" {
    pub fn DwmGetWindowAttribute(h: H, attr: u32, data: *mut i32, size: u32) -> i32;
    pub fn DwmUnregisterThumbnail(h: H) -> i32;
}
#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(h: H, cmd: H, path: *const u16, params: H, dir: H, how: i32) -> H;
}
#[link(name = "runtimeobject")]
extern "system" {
    pub fn RoInitialize(init: i32) -> i32;
}
#[link(name = "wininet")]
extern "system" {
    fn InternetGetConnectedState(result: &mut u32, flags: u32) -> i32;
}
pub fn connected() -> bool {
    unsafe { InternetGetConnectedState(&mut 0, 0) != 0 }
}
pub fn shell(path: &str) -> bool {
    unsafe { ShellExecuteW(0, 0, wide(path).as_ptr(), 0, 0, 1) > 32 }
}
pub fn from_buf(t: &[u16]) -> String {
    String::from_utf16_lossy(t.split(|v| *v == 0).next().unwrap_or_default())
}
pub fn class(h: H) -> String {
    let mut v = [0; 256];
    unsafe {
        GetClassNameW(h, v.as_mut_ptr(), 256);
    }
    from_buf(&v)
}
pub fn pid(h: H) -> u32 {
    let mut p = 0;
    unsafe {
        GetWindowThreadProcessId(h, &mut p);
    }
    p
}
pub fn info(id: u32) -> (String, String) {
    let mut path = [0; 4096];
    let mut app = [0; 512];
    unsafe {
        let h = OpenProcess(0x1000, 0, id);
        if h != 0 {
            let mut n = 4096;
            QueryFullProcessImageNameW(h, 0, path.as_mut_ptr(), &mut n);
            n = 512;
            GetApplicationUserModelId(h, &mut n, app.as_mut_ptr());
            CloseHandle(h);
        }
    }
    (from_buf(&path), from_buf(&app))
}
pub fn message(s: &str) {
    unsafe {
        MessageBoxW(0, wide(s).as_ptr(), wide("Pixel Launcher").as_ptr(), 0x40);
    }
}
// All the Pixel Desktop 5.x versions use this one session-local dock slot.
pub const DOCK_MUTEX: &str = "Local\\Pixel.Desktop.23d31aa8.Desktop22.v1";
pub const BUSY_EXIT: i32 = 72;
pub const OTHER_DOCK: &str = "Уже запущена другая копия Pixel. Выберите «Выход» в меню работающего дока и повторите запуск. Ваши настройки останутся на месте.";
pub fn dock_window(process: Option<u32>) -> Option<H> {
    let class_name = wide("PixelDesktop.Native5");
    for name in ["Pixel Launcher · Док", "Pixel Desktop · Док"] {
        let title = wide(name);
        let mut after = 0;
        loop {
            let h = unsafe { FindWindowExW(0, after, class_name.as_ptr(), title.as_ptr()) };
            if h == 0 || h == after {
                break;
            }
            if process.is_none_or(|id| pid(h) == id) {
                return Some(h);
            }
            after = h;
        }
    }
    None
}
pub fn cursor() -> Pt {
    let mut p = Pt::default();
    unsafe {
        GetCursorPos(&mut p);
    }
    p
}
pub fn key(k: i32) -> bool {
    unsafe { GetAsyncKeyState(k) < 0 }
}
pub fn foreground() -> H {
    unsafe { GetForegroundWindow() }
}
pub fn time() -> i64 {
    unsafe { GetTickCount64() as i64 }
}
pub fn dpi() -> f32 {
    unsafe { GetDpiForSystem() as f32 / 96. }
}
#[link(name = "shcore")]
extern "system" {
    fn GetDpiForMonitor(mon: H, kind: u32, x: &mut u32, y: &mut u32) -> i32;
}
pub fn scale_for(mon: H) -> f32 {
    unsafe {
        let mut x = 0;
        if GetDpiForMonitor(mon, 0, &mut x, &mut 0) == 0 && x > 0 {
            x as f32 / 96.
        } else {
            dpi()
        }
    }
}
pub fn motion() -> bool {
    unsafe {
        let mut contrast = [16u32, 0, 0, 0];
        let mut a = 0i32;
        SystemParametersInfoW(0x42, 16, contrast.as_mut_ptr().cast(), 0);
        contrast[1] & 1 == 0
            && SystemParametersInfoW(0x1042, 0, (&mut a as *mut i32).cast(), 0) != 0
            && a != 0
    }
}
pub fn date() -> Date {
    let mut d = Date::default();
    unsafe {
        GetLocalTime(&mut d);
    }
    d
}
impl Date {
    pub fn clock(&self, twelve: bool) -> String {
        if twelve {
            format!(
                "{}:{:02} {}",
                (self.hour + 11) % 12 + 1,
                self.min,
                if self.hour >= 12 { "PM" } else { "AM" }
            )
        } else {
            format!("{:02}:{:02}", self.hour, self.min)
        }
    }
    pub fn day(&self) -> String {
        format!(
            "{}, {} {}",
            [
                "Воскресенье",
                "Понедельник",
                "Вторник",
                "Среда",
                "Четверг",
                "Пятница",
                "Суббота"
            ][self.dow as usize],
            self.day,
            [
                "",
                "января",
                "февраля",
                "марта",
                "апреля",
                "мая",
                "июня",
                "июля",
                "августа",
                "сентября",
                "октября",
                "ноября",
                "декабря"
            ][self.month as usize]
        )
    }
}
pub fn power() -> String {
    unsafe {
        let mut p = Power::default();
        if GetSystemPowerStatus(&mut p) != 0 && p.percent <= 100 && p.flag & 128 == 0 {
            format!("{}%", p.percent)
        } else {
            "От сети".into()
        }
    }
}
pub fn monitors() -> Vec<(H, Monitor)> {
    unsafe extern "system" fn add(h: H, _: H, _: *mut Rect, data: H) -> i32 {
        let out = &mut *(data as *mut Vec<(H, Monitor)>);
        if let Some(m) = monitor(h) {
            out.push((h, m));
        }
        1
    }
    let mut list: Vec<(H, Monitor)> = vec![];
    unsafe {
        EnumDisplayMonitors(0, 0, add, &mut list as *mut _ as H);
    }
    list.sort_by_key(|m| m.1.flags & 1 == 0);
    list
}
pub fn monitor(h: H) -> Option<Monitor> {
    let mut m = Monitor {
        size: size_of::<Monitor>() as u32,
        ..Default::default()
    };
    unsafe { (GetMonitorInfoW(h, &mut m) != 0).then_some(m) }
}
pub fn bounds(h: H) -> Rect {
    let mut r = Rect::default();
    unsafe {
        GetWindowRect(h, &mut r);
    }
    r
}
pub fn visible(h: H) -> bool {
    unsafe { IsWindowVisible(h) != 0 }
}
pub fn iconic(h: H) -> bool {
    unsafe { IsIconic(h) != 0 }
}
#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub h: H,
    pub msg: u32,
    pub wp: usize,
    pub lp: H,
}
thread_local! {static EVENTS:RefCell<VecDeque<Event>>=const{RefCell::new(VecDeque::new())};static QUIET:RefCell<Vec<H>>=const{RefCell::new(vec![])};}
thread_local! {static DIRS:RefCell<VecDeque<String>>=const{RefCell::new(VecDeque::new())};}
pub fn pending_dir() -> Option<String> {
    DIRS.with_borrow_mut(VecDeque::pop_front)
}
unsafe extern "system" fn proc(h: H, msg: u32, wp: usize, lp: H) -> H {
    if msg == 0x4a {
        if class(wp as H) != pixel_files::WINDOW_CLASS || DIRS.with_borrow(|v| v.len() >= 16) {
            return 0;
        }
        let Some(dir) = pixel_files::dock_path(lp) else {
            return 0;
        };
        DIRS.with_borrow_mut(|dirs| dirs.push_back(dir));
        EVENTS.with_borrow_mut(|q| {
            q.push_back(Event {
                h,
                msg: 0x8053,
                wp: 0,
                lp: 0,
            })
        });
        return 1;
    }
    if msg == 0x21 && QUIET.with_borrow(|v| v.contains(&h)) {
        return 3;
    }
    if msg == 0x11 {
        return 1;
    }
    if matches!(
        msg,
        0x201
            | 0x202
            | 0x205
            | 0x20a
            | 0x100
            | 0x102
            | 0x10
            | 0x16
            | 0x1a
            | 0x7e
            | 0x8051
            | 0x8052
            | 0x8054
            | 0x8055
            | 0x215
            | 0x218
            | 0x2e0
    ) {
        EVENTS.with_borrow_mut(|q| q.push_back(Event { h, msg, wp, lp }));
        return 0;
    }
    DefWindowProcW(h, msg, wp, lp)
}
pub fn register() {
    unsafe {
        let m = GetModuleHandleW(0);
        let s = wide("PixelDesktop.Native5");
        let wc = Wc {
            style: 0,
            proc,
            cls: 0,
            wnd: 0,
            module: m,
            icon: LoadIconW(m, 1),
            cursor: LoadCursorW(0, 32512),
            brush: 0,
            menu: 0,
            name: s.as_ptr(),
        };
        assert_ne!(RegisterClassW(&wc), 0);
    }
}
pub fn create(title: &str, quiet: bool, pass: bool, app: bool, top: bool) -> H {
    unsafe {
        let ex = 0x80000
            | if top { 8 } else { 0 }
            | if app { 0x40000 } else { 0x80 }
            | if pass {
                0x8000020
            } else if quiet {
                0x8000000
            } else {
                0
            };
        let h = CreateWindowExW(
            ex,
            wide("PixelDesktop.Native5").as_ptr(),
            wide(&format!("Pixel Launcher · {title}")).as_ptr(),
            0x80000000,
            0,
            0,
            1,
            1,
            0,
            0,
            GetModuleHandleW(0),
            0,
        );
        assert_ne!(h, 0);
        if quiet {
            QUIET.with_borrow_mut(|v| v.push(h));
        }
        h
    }
}
#[cfg(feature = "qa")]
pub fn pull_dir_event() -> Option<Event> {
    EVENTS.with_borrow_mut(|q| {
        q.iter()
            .position(|e| e.msg == 0x8053)
            .and_then(|i| q.remove(i))
    })
}
#[cfg(feature = "qa")]
pub fn pull_dir_event_for_test() -> Option<Event> {
    EVENTS.with_borrow_mut(|q| {
        q.iter()
            .position(|e| e.msg == 0x20a)
            .and_then(|i| q.remove(i))
    })
}
pub fn wait() -> Option<Option<Event>> {
    if let Some(e) = EVENTS.with_borrow_mut(VecDeque::pop_front) {
        return Some(Some(e));
    }
    let mut m = Msg::default();
    unsafe {
        if GetMessageW(&mut m, 0, 0, 0) <= 0 {
            return None;
        }
        TranslateMessage(&m);
        DispatchMessageW(&m);
    }
    if m.id == 0x113 {
        Some(None)
    } else {
        Some(EVENTS.with_borrow_mut(VecDeque::pop_front))
    }
}
pub fn timer(h: H, ms: u32) {
    unsafe {
        SetTimer(h, 1, ms, 0);
    }
}
pub fn hide(h: H) {
    unsafe {
        ShowWindow(h, 0);
    }
}
pub fn activate(h: H) {
    unsafe {
        if IsIconic(h) != 0 {
            ShowWindow(h, 9);
        }
        SetForegroundWindow(h);
        SetFocus(h);
    }
}
pub fn present(h: H, c: &Canvas, x: i32, y: i32, shift: i32, opacity: u8, top: bool) -> bool {
    let src = Pt {
        x: 0,
        y: (-shift).max(0),
    };
    let pos = Pt {
        x,
        y: y + shift.max(0),
    };
    let sz = Pt {
        x: c.w,
        y: (c.h - shift.abs()).max(1),
    };
    unsafe {
        if UpdateLayeredWindow(h, 0, &pos, &sz, c.dc, &src, 0, &[0, 0, opacity, 1], 2) == 0 {
            return false;
        }
        if !visible(h) {
            if top {
                SetWindowPos(h, -1, 0, 0, 0, 0, 0x13);
            }
            ShowWindow(h, 8);
        }
    }
    true
}
pub fn choose_file(save: bool, folder: bool, any_file: bool) -> Option<String> {
    use windows::{
        core::*,
        Win32::{System::Com::*, UI::Shell::*},
    };
    unsafe {
        let dialog: IFileDialog = CoCreateInstance(
            if save {
                &FileSaveDialog
            } else {
                &FileOpenDialog
            },
            None,
            CLSCTX_INPROC_SERVER,
        )
        .ok()?;
        let mut flags = dialog.GetOptions().ok()? | FOS_FORCEFILESYSTEM;
        if folder {
            flags |= FOS_PICKFOLDERS;
        } else if !any_file {
            let _ = dialog.SetDefaultExtension(w!("pixel"));
            let _ = dialog.SetFileTypes(&[Common::COMDLG_FILTERSPEC {
                pszName: w!("Профиль Pixel Launcher"),
                pszSpec: w!("*.pixel"),
            }]);
        }
        let _ = dialog.SetOptions(flags);
        dialog.Show(None).ok()?;
        let p = dialog
            .GetResult()
            .ok()?
            .GetDisplayName(SIGDN_FILESYSPATH)
            .ok()?;
        let name = p.to_string().ok();
        CoTaskMemFree(Some(p.0.cast()));
        name
    }
}
pub fn paste() -> String {
    use windows::Win32::System::{DataExchange::*, Memory::*};
    unsafe {
        if OpenClipboard(None).is_err() {
            return String::new();
        }
        let s = (|| {
            let data = GetClipboardData(13).ok()?;
            let mem = windows::Win32::Foundation::HGLOBAL(data.0);
            let ptr = GlobalLock(mem);
            if ptr.is_null() {
                return None;
            }
            let text = from_buf(std::slice::from_raw_parts(
                ptr.cast(),
                (GlobalSize(mem) / 2).min(1024),
            ));
            let _ = GlobalUnlock(mem);
            Some(text)
        })();
        let _ = CloseClipboard();
        s.unwrap_or_default()
    }
}
