//! HWND discovery and commands. No input injection or global keyboard hooks.
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
type H = isize;
type Visitor = unsafe extern "system" fn(H, isize) -> i32;
type Event = unsafe extern "system" fn(H, u32, H, i32, i32, u32, u32);
use crate::platform::Rect;
#[link(name = "user32")]
extern "system" {
    fn EnumWindows(callback: Visitor, data: isize) -> i32;
    fn GetWindowThreadProcessId(h: H, p: *mut u32) -> u32;
    fn GetWindowLongW(h: H, index: i32) -> u32;
    fn IsIconic(h: H) -> i32;
    fn IsWindowVisible(h: H) -> i32;
    fn GetWindow(h: H, what: u32) -> H;
    fn GetWindowRect(h: H, r: *mut Rect) -> i32;
    fn GetWindowTextW(h: H, text: *mut u16, size: i32) -> i32;
    fn GetClassNameW(h: H, text: *mut u16, size: i32) -> i32;
    fn SetForegroundWindow(h: H) -> i32;
    fn GetForegroundWindow() -> H;
    fn ShowWindowAsync(h: H, how: i32) -> i32;
    fn PostMessageW(h: H, msg: u32, wp: usize, lp: isize) -> i32;
    fn SetWinEventHook(
        first: u32,
        last: u32,
        dll: H,
        callback: Event,
        pid: u32,
        tid: u32,
        flags: u32,
    ) -> H;
    fn UnhookWinEvent(h: H) -> i32;
}
#[link(name = "dwmapi")]
extern "system" {
    fn DwmGetWindowAttribute(h: H, attr: u32, value: *mut i32, size: u32) -> i32;
}

unsafe fn pid(h: H) -> u32 {
    let mut p = 0;
    GetWindowThreadProcessId(h, &mut p);
    p
}
unsafe fn shell(h: H) -> bool {
    let mut buf = [0u16; 256];
    let n = GetClassNameW(h, buf.as_mut_ptr(), 256) as usize;
    matches!(
        String::from_utf16_lossy(&buf[..n]).as_str(),
        "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "Windows.UI.Core.CoreWindow"
            | "DV2ControlHost"
            | "MultitaskingViewFrame"
            | "XamlExplorerHostIslandWindow"
    )
}
unsafe fn cloaked(h: H) -> bool {
    let mut flag = 0;
    DwmGetWindowAttribute(h, 14, &mut flag, 4) == 0 && flag != 0
}
pub unsafe extern "system" fn action(op: i32, h: H, p: u32, mut foreground: H) -> i32 {
    if h == 0 || p == 0 || pid(h) != p || IsWindowVisible(h) == 0 {
        return 0;
    }
    let ok = match op {
        0 => true,
        1 => {
            for _ in 0..12 {
                if foreground == 0 {
                    break;
                }
                if foreground == h {
                    return 1;
                }
                foreground = GetWindow(foreground, 4);
            }
            false
        }
        2 => IsIconic(h) == 0 && ShowWindowAsync(h, 6) != 0,
        3 => IsIconic(h) == 0 && PostMessageW(h, 0x112, 0xf020, 0) != 0,
        4 => {
            if IsIconic(h) != 0 {
                ShowWindowAsync(h, 9);
            }
            SetForegroundWindow(h) != 0 || GetForegroundWindow() == h
        }
        5 => p != std::process::id() && !shell(h) && PostMessageW(h, 0x10, 0, 0) != 0,
        _ => false,
    };
    ok as i32
}

type Visit = unsafe extern "system" fn(H, u32, *const u16);
unsafe extern "system" fn candidate(h: H, data: isize) -> i32 {
    let p = pid(h);
    if p == 0 || p == std::process::id() || IsWindowVisible(h) == 0 {
        return 1;
    }
    let style = GetWindowLongW(h, -20);
    if style & 0x08000080 != 0 || (GetWindow(h, 4) != 0 && style & 0x40000 == 0) || cloaked(h) {
        return 1;
    }
    let mut title = [0u16; 1024];
    if GetWindowTextW(h, title.as_mut_ptr(), 1024) > 0 && !shell(h) {
        let visit = *(data as *const Visit);
        visit(h, p, title.as_ptr());
    }
    1
}
pub unsafe extern "system" fn scan(visit: Visit) {
    EnumWindows(candidate, &visit as *const _ as isize);
}

struct Screen {
    area: Rect,
    found: bool,
}
fn covers(r: Rect, s: Rect, caption: bool) -> bool {
    r.l <= s.l + 1
        && r.t <= s.t + 1
        && r.r >= s.r - 1
        && r.b >= s.b - 1
        && (!caption
            || (r.l.abs_diff(s.l) <= 1 && r.t.abs_diff(s.t) <= 1 && r.b.abs_diff(s.b) <= 1))
}
unsafe extern "system" fn inspect(h: H, data: isize) -> i32 {
    let screen = &mut *(data as *mut Screen);
    let s = screen.area;
    if IsWindowVisible(h) == 0 || IsIconic(h) != 0 || pid(h) == std::process::id() {
        return 1;
    }
    let ex = GetWindowLongW(h, -20);
    let mut r = Rect::default();
    if ex & 0x08000020 != 0
        || GetWindowRect(h, &mut r) == 0
        || r.l >= s.r
        || r.r <= s.l
        || r.t >= s.b
        || r.b <= s.t
        || (r.r as i64 - r.l as i64) * 10 < (s.r - s.l) as i64 * 3
        || (r.b as i64 - r.t as i64) * 10 < (s.b - s.t) as i64 * 3
        || shell(h)
        || cloaked(h)
    {
        return 1;
    }
    screen.found = covers(r, s, GetWindowLongW(h, -16) & 0xc00000 != 0);
    let x = r.l.midpoint(r.r);
    let y = r.t.midpoint(r.b);
    (!screen.found && (ex & 0x80 != 0 || x < s.l || x >= s.r || y < s.t || y >= s.b)) as i32
}
pub unsafe extern "system" fn fullscreen(l: i32, t: i32, r: i32, b: i32) -> i32 {
    let mut state = Screen {
        area: Rect { l, t, r, b },
        found: false,
    };
    EnumWindows(inspect, &mut state as *mut _ as isize);
    state.found as i32
}

// Out-of-context events are delivered on the dispatcher's thread. Coalesce
// bursts, leaving the periodic scan as a fallback for restricted windows.
static DOCK: AtomicIsize = AtomicIsize::new(0);
static LAST: AtomicU32 = AtomicU32::new(0);
unsafe extern "system" fn event(_: H, e: u32, h: H, object: i32, child: i32, _: u32, ms: u32) {
    if h == 0 || object != 0 || child != 0 {
        return;
    }
    let dock = DOCK.load(Ordering::Relaxed);
    if dock != 0 && (e == 3 || ms.wrapping_sub(LAST.load(Ordering::Relaxed)) > 60) {
        LAST.store(ms, Ordering::Relaxed);
        PostMessageW(dock, 0x8051, if e == 3 { h as usize } else { 0 }, 0);
    }
}
thread_local! {static HOOKS:std::cell::RefCell<Vec<H>>=const{std::cell::RefCell::new(Vec::new())};}
pub unsafe extern "system" fn listen(dock: H) {
    DOCK.store(dock, Ordering::Relaxed);
    HOOKS.with_borrow_mut(|hooks| {
        for hook in hooks.drain(..) {
            UnhookWinEvent(hook);
        }
        if dock != 0 {
            for (first, last) in [(3, 3), (0x16, 0x17), (0x8001, 0x8003)] {
                let hook = SetWinEventHook(first, last, 0, event, 0, 0, 2);
                if hook != 0 {
                    hooks.push(hook);
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fullscreen_vs_maximized() {
        let s = Rect {
            l: -1920,
            t: 0,
            r: 0,
            b: 1080,
        };
        assert!(covers(s, s, false));
        assert!(!covers(
            Rect {
                l: -1928,
                t: -8,
                r: 8,
                b: 1088
            },
            s,
            true
        ));
        assert!(!covers(Rect { b: 1032, ..s }, s, false));
    }
    #[test]
    fn stale_target_is_ignored() {
        unsafe {
            assert_eq!(action(2, 0, 42, 0), 0);
        }
    }
}
