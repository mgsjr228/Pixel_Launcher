//! A tray lease is valid only for the original verified Explorer HWND.
//! The helper process has no hide command. All work-area changes are session-only.
use crate::{config::write, platform::*, update::profile, wide};
use std::{
    fs,
    process::{Child, Command},
    time::Duration,
};
#[repr(C)]
#[derive(Default)]
struct Packet {
    size: u32,
    window: H,
    message: u32,
    edge: u32,
    rect: Rect,
    param: H,
}
#[link(name = "shell32")]
extern "system" {
    fn SHAppBarMessage(op: u32, packet: &mut Packet) -> usize;
}
fn packet(h: H) -> Packet {
    Packet {
        size: std::mem::size_of::<Packet>() as u32,
        window: h,
        message: 0x8052,
        edge: 1,
        ..Default::default()
    }
}
#[derive(Default)]
pub struct Edge {
    pub h: H,
    pub slot: Option<Rect>,
    pub last: Option<(Rect, i32)>,
}
impl Edge {
    pub fn release(&mut self) {
        if self.last.take().is_some() {
            unsafe {
                SHAppBarMessage(1, &mut packet(self.h));
            }
        }
        self.slot = None;
    }
    pub fn set(&mut self, m: Monitor, height: i32, on: bool) {
        if !on {
            self.release();
            return;
        }
        if self.last == Some((m.bounds, height)) && self.slot.is_some_and(|s| m.work.t == s.b) {
            return;
        }
        let mut d = packet(self.h);
        unsafe {
            if self.last.is_none() && SHAppBarMessage(0, &mut d) == 0 {
                return;
            }
            self.last = Some((m.bounds, height));
            d.rect = m.bounds;
            d.rect.b = d.rect.t + height;
            if SHAppBarMessage(2, &mut d) == 0 {
                self.release();
                return;
            }
            d.rect.b = d.rect.t + height;
            if SHAppBarMessage(3, &mut d) == 0 || d.rect.h() != height {
                self.release();
                return;
            }
            self.slot = Some(d.rect);
        }
    }
}
impl Drop for Edge {
    fn drop(&mut self) {
        self.release();
    }
}
const CONSENT: &str = "Pixel Desktop 2.2 / local opt-in";
pub fn enabled() -> bool {
    fs::read_to_string(profile().join("Pixel.tray-enabled"))
        .is_ok_and(|v| v.trim_start_matches('\u{feff}') == CONSENT)
}
pub fn consent(on: bool) {
    let path = profile().join("Pixel.tray-enabled");
    if on {
        let _ = write(&path, CONSENT.as_bytes());
    } else if enabled() {
        let _ = fs::remove_file(path);
    }
}
fn log(s: &str) {
    use std::io::Write;
    let path = profile().join("Pixel.tray.log");
    let reset = fs::metadata(&path).is_ok_and(|m| m.len() > 8192);
    if let Ok(mut f) = fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(reset)
        .append(!reset)
        .open(path)
    {
        let _ = writeln!(f, "{} {s}", time());
    }
}
fn journal() -> std::path::PathBuf {
    profile().join("Pixel.guard4")
}
#[derive(Clone, Copy, Default)]
struct Lease {
    h: H,
    pid: u32,
    owner: u32,
    token: u64,
    bottom: i32,
    edge: i32,
}
impl Lease {
    fn store(self) -> bool {
        write(
            &journal(),
            format!(
                "{} {} {} {} {} {}",
                self.h, self.pid, self.owner, self.token, self.bottom, self.edge
            )
            .as_bytes(),
        )
        .is_ok()
    }
    fn load() -> Option<Self> {
        let s = fs::read_to_string(journal()).ok()?;
        let mut fields = s.split_whitespace();
        Some(Self {
            h: fields.next()?.parse().ok()?,
            pid: fields.next()?.parse().ok()?,
            owner: fields.next()?.parse().ok()?,
            token: fields.next()?.parse().ok()?,
            bottom: fields.next()?.parse().ok()?,
            edge: fields.next()?.parse().ok()?,
        })
    }
    fn ours(self) -> bool {
        Self::load()
            .is_some_and(|v| v.token == self.token && v.h == self.h && v.owner == self.owner)
    }
    fn valid(self) -> bool {
        if cfg!(feature = "qa") {
            return self.h != 0
                && class(self.h) == "PixelDesktop.Native5"
                && pid(self.h) == self.pid
                && same_process(self.pid);
        }
        self.h != 0
            && matches!(
                class(self.h).as_str(),
                "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
            )
            && pid(self.h) == self.pid
            && self.pid != 0
            && self.pid == pid(unsafe { GetShellWindow() })
            && info(self.pid).0.eq_ignore_ascii_case(&format!(
                "{}\\explorer.exe",
                std::env::var("WINDIR").unwrap_or_default()
            ))
    }
    fn retired(self) -> bool {
        if pid(self.h) != self.pid {
            return true;
        }
        !cfg!(feature = "qa")
            && (!matches!(
                class(self.h).as_str(),
                "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
            ) || unsafe { GetShellWindow() != 0 && pid(GetShellWindow()) != self.pid })
    }
    fn retire(self) -> bool {
        if !self.retired() {
            return false;
        }
        if self.ours() {
            let _ = fs::remove_file(journal());
        }
        true
    }
    fn adjust(self, expand: bool) -> bool {
        if cfg!(feature = "qa") || self.bottom == self.edge {
            return true;
        }
        let Some(m) = monitor(unsafe { MonitorFromWindow(self.h, 0) }) else {
            return true;
        };
        let r = bounds(self.h);
        let mut area = m.work;
        if m.bounds.b != self.edge
            || r.t.abs_diff(self.bottom) > 2
            || r.b.abs_diff(self.edge) > 2
            || r.w() < m.bounds.w() * 3 / 4
            || self.bottom < m.bounds.t + m.bounds.h() / 2
        {
            return true;
        }
        let (from, to) = if expand {
            (self.bottom, self.edge)
        } else {
            (self.edge, self.bottom)
        };
        if area.b != from || area.t >= to {
            return true;
        }
        area.b = to;
        let ok = unsafe { SystemParametersInfoW(0x2f, 0, (&mut area as *mut Rect).cast(), 0) != 0 };
        if ok && monitor(unsafe { MonitorFromWindow(self.h, 0) }).is_some_and(|v| v.work.b == to) {
            log(&format!("WORKAREA {from} -> {to}"));
            true
        } else {
            false
        }
    }
    fn restore(self) -> bool {
        if !self.ours() {
            return true;
        }
        if !self.valid() {
            return false;
        }
        if !visible(self.h) {
            unsafe {
                ShowWindowAsync(self.h, 8);
            }
        }
        for _ in 0..30 {
            if visible(self.h) {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let ok = visible(self.h) && self.valid() && self.adjust(false);
        if ok && self.ours() {
            let _ = fs::remove_file(journal());
            log("RESTORED visible=true");
        }
        ok
    }
    fn event(self, s: &str) -> H {
        unsafe {
            CreateEventW(
                0,
                0,
                0,
                wide(&format!("Local\\Pixel4.{}.{}.{s}", self.owner, self.token)).as_ptr(),
            )
        }
    }
}
fn same_process(id: u32) -> bool {
    std::env::current_exe().is_ok_and(|e| e.to_string_lossy().eq_ignore_ascii_case(&info(id).0))
}
pub fn recover(disable: bool) -> bool {
    if disable {
        consent(false);
    }
    if let Some(l) = Lease::load() {
        if !l.valid() && l.retire() {
            return true;
        }
        l.restore()
    } else {
        !journal().exists()
    }
}
pub fn watch(token: u64) {
    let Some(l) = Lease::load().filter(|l| l.token == token && same_process(l.owner) && l.valid())
    else {
        return;
    };
    unsafe {
        let process = OpenProcess(0x100000, 0, l.owner);
        if process == 0 {
            return;
        }
        let ready = l.event("ready");
        let beat = l.event("beat");
        if ready == 0 || beat == 0 {
            return;
        }
        SetEvent(ready);
        let mut last = time();
        while WaitForSingleObject(process, 320) == 258 && l.ours() {
            if WaitForSingleObject(beat, 0) == 0 {
                last = time();
            }
            if time() - last > 10500 {
                break;
            }
        }
        if l.ours() && !l.retire() {
            log("WATCHDOG restoring");
            consent(false);
            for _ in 0..4 {
                if l.restore() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(220));
            }
        }
        CloseHandle(ready);
        CloseHandle(beat);
        CloseHandle(process);
    }
}
#[derive(Default)]
pub struct Guard {
    lease: Option<Lease>,
    child: Option<Child>,
    beat: H,
    last: i64,
    retries: u8,
}
impl Guard {
    pub fn active(&self) -> bool {
        self.lease.is_some()
    }
    pub fn start(&mut self, display: H) -> bool {
        if self.active() {
            return true;
        }
        if cfg!(feature = "qa")
            || journal().exists()
            || unsafe { SHAppBarMessage(4, &mut packet(0)) & 1 != 0 }
        {
            return false;
        }
        let Some(m) = monitor(display) else {
            return false;
        };
        for name in ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"] {
            let mut h = 0;
            loop {
                h = unsafe { FindWindowExW(0, h, wide(name).as_ptr(), std::ptr::null()) };
                if h == 0 {
                    break;
                }
                if !visible(h) || unsafe { MonitorFromWindow(h, 0) } != display {
                    continue;
                }
                let r = bounds(h);
                let bottom = if r.t.abs_diff(m.work.b) <= 2 && r.b.abs_diff(m.bounds.b) <= 2 {
                    m.work.b
                } else {
                    m.bounds.b
                };
                if self.acquire(h, bottom, m.bounds.b) {
                    return true;
                }
            }
        }
        false
    }
    pub fn acquire(&mut self, h: H, bottom: i32, edge: i32) -> bool {
        let l = Lease {
            h,
            pid: pid(h),
            owner: std::process::id(),
            token: time() as u64,
            bottom,
            edge,
        };
        if !l.valid() || !visible(h) || journal().exists() || !l.store() {
            return false;
        }
        self.lease = Some(l);
        let ready = l.event("ready");
        self.beat = l.event("beat");
        self.child = std::env::current_exe().ok().and_then(|exe| {
            Command::new(exe)
                .arg("--watch-tray")
                .arg(l.token.to_string())
                .spawn()
                .ok()
        });
        let ok = self.child.is_some()
            && self.beat != 0
            && ready != 0
            && unsafe { WaitForSingleObject(ready, 3500) == 0 };
        unsafe {
            CloseHandle(ready);
        }
        if ok && l.valid() && visible(h) && l.ours() {
            unsafe {
                SetEvent(self.beat);
                ShowWindowAsync(h, 0);
            }
            for _ in 0..45 {
                if !visible(h) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(12));
            }
            if !visible(h) && l.adjust(true) {
                log("HIDDEN visible=false guard=ready");
                return true;
            }
        }
        self.release();
        false
    }
    pub fn moved_or_retired(&self, display: H) -> bool {
        self.lease
            .is_some_and(|l| l.retired() || unsafe { MonitorFromWindow(l.h, 0) != display })
    }
    pub fn pulse(&mut self) -> bool {
        let Some(l) = self.lease else {
            return true;
        };
        if !l.ours()
            || !l.valid()
            || self
                .child
                .as_mut()
                .and_then(|v| v.try_wait().ok())
                .flatten()
                .is_some()
        {
            self.release();
            consent(false);
            return false;
        }
        unsafe {
            SetEvent(self.beat);
        }
        if time() - self.last > 3000 {
            self.last = time();
            self.retries = 0;
        }
        if visible(l.h) {
            self.retries += 1;
            if self.retries > 3 {
                self.release();
                consent(false);
                return false;
            }
            unsafe {
                ShowWindowAsync(l.h, 0);
            }
        } else {
            l.adjust(true);
        }
        true
    }
    pub fn release(&mut self) {
        if let Some(l) = self.lease.take() {
            if !l.retire() && !l.restore() {
                log("RESTORE unconfirmed");
                consent(false);
            }
        }
        self.child = None;
        if self.beat != 0 {
            unsafe {
                CloseHandle(self.beat);
            }
            self.beat = 0;
        }
    }
}
impl Drop for Guard {
    fn drop(&mut self) {
        self.release();
    }
}
