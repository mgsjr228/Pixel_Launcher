//! An optional, process-lifetime shortcut for a bare left/right Win tap.
//! Pass all shortcuts through. No key history, character conversion or storage.
use crate::platform::{key, H};
use std::{cell::Cell, thread::JoinHandle};
use windows::Win32::{
    Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentThreadId() -> u32;
}
const OWN: usize = 0x501ed531;
pub const TOGGLE: u32 = 0x8055;
#[derive(Clone, Copy, Default)]
struct Tap {
    win: u32,
    combo: bool,
}
impl Tap {
    fn update(&mut self, k: u32, down: bool, held: bool) -> bool {
        if !matches!(k, 0x5b | 0x5c) {
            if self.win != 0 {
                self.combo = true;
            }
            return false;
        }
        if down {
            if self.win == 0 {
                self.win = k;
                self.combo = held;
            } else if self.win != k || held {
                self.combo = true;
            }
            return false;
        }
        let hit = self.win == k && !self.combo && !held;
        *self = Self::default();
        hit
    }
}
thread_local! {
    static TAP:Cell<Tap>=Cell::new(Tap::default());
    static TARGET:Cell<H>=const{Cell::new(0)};
}
unsafe extern "system" fn shortcut(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == 0 && lp.0 != 0 {
        let e = &*(lp.0 as *const KBDLLHOOKSTRUCT);
        if e.dwExtraInfo != OWN {
            let mut tap = TAP.get();
            let win = matches!(e.vkCode, 0x5b | 0x5c);
            if win || tap.win != 0 {
                let held = win
                    && [
                        16,
                        17,
                        18,
                        1,
                        2,
                        4,
                        if e.vkCode == 0x5b { 0x5c } else { 0x5b },
                    ]
                    .into_iter()
                    .any(key);
                let fire = tap.update(
                    e.vkCode,
                    matches!(wp.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN),
                    held,
                );
                TAP.set(tap);
                if fire && TARGET.get() != 0 {
                    // Leave Win down available to Windows throughout the chord.
                    // Mask only a single tap by completing it with an unassigned
                    // key and the original key-up in a single input batch.
                    let input = |vk: u16, flags| INPUT {
                        r#type: INPUT_KEYBOARD,
                        Anonymous: INPUT_0 {
                            ki: KEYBDINPUT {
                                wVk: VIRTUAL_KEY(vk),
                                dwFlags: flags,
                                dwExtraInfo: OWN,
                                ..Default::default()
                            },
                        },
                    };
                    let batch = [
                        input(0xe8, KEYBD_EVENT_FLAGS(0)),
                        input(0xe8, KEYEVENTF_KEYUP),
                        input(e.vkCode as u16, KEYEVENTF_KEYUP | KEYEVENTF_EXTENDEDKEY),
                    ];
                    if SendInput(&batch, std::mem::size_of::<INPUT>() as i32) == 3 {
                        let _ = PostMessageW(HWND(TARGET.get() as _), TOGGLE, WPARAM(0), LPARAM(0));
                        return LRESULT(1);
                    }
                }
            }
        }
    }
    CallNextHookEx(None, code, wp, lp)
}
#[derive(Default)]
pub struct Listener {
    thread: Option<(u32, JoinHandle<()>)>,
}
impl Listener {
    pub fn enable(&mut self, h: H, on: bool) -> bool {
        if !on {
            self.stop();
            return true;
        }
        if self.thread.is_some() {
            return true;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let Ok(worker) = std::thread::Builder::new()
            .name("Pixel Start".into())
            .spawn(move || unsafe {
                TARGET.set(h);
                let mut msg = MSG::default();
                let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
                let module = HINSTANCE(crate::platform::GetModuleHandleW(0) as _);
                let Ok(hook) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(shortcut), module, 0) else {
                    return;
                };
                if tx.send(GetCurrentThreadId()).is_ok() {
                    while GetMessageW(&mut msg, None, 0, 0).0 > 0 {}
                }
                TARGET.set(0);
                let _ = UnhookWindowsHookEx(hook);
            })
        else {
            return false;
        };
        let Ok(id) = rx.recv() else {
            return false;
        };
        self.thread = Some((id, worker));
        true
    }
    fn stop(&mut self) {
        if let Some((id, thread)) = self.thread.take() {
            unsafe {
                if PostThreadMessageW(id, WM_QUIT, WPARAM(0), LPARAM(0)).is_ok() {
                    let _ = thread.join();
                }
            }
        }
    }
}
impl Drop for Listener {
    fn drop(&mut self) {
        self.stop()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tap_only() {
        for k in [0x5b, 0x5c] {
            let mut t = Tap::default();
            assert!(!t.update(k, true, false));
            assert!(!t.update(k, true, false));
            assert!(t.update(k, false, false));
            assert!(!t.update(k, false, false));
            for other in [
                0x45, 0x44, 0x4c, 0x52, 0x58, 0x09, 0x10, 0x11, 0x20, 0x31, 0x25,
            ] {
                assert!(!t.update(k, true, false));
                assert!(!t.update(other, true, false));
                assert!(!t.update(other, false, false));
                assert!(!t.update(k, false, false));
            }
            assert!(!t.update(k, true, true));
            assert!(!t.update(k, false, false));
        }
    }
}
