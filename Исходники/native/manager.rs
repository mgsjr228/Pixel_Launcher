//! Pixel window layouts keep Windows in charge of composition and z-order.
use crate::{app::App, catalog::Win, island::pager, paint::Palette, platform::*, view::*};
use std::collections::HashMap;
type Target = (H, u32);
#[derive(Clone, Copy, Default)]
#[repr(C)]
struct Placement {
    size: u32,
    flags: u32,
    cmd: u32,
    min: Pt,
    max: Pt,
    normal: Rect,
}
#[link(name = "user32")]
extern "system" {
    fn GetWindowPlacement(h: H, placement: &mut Placement) -> i32;
    fn SetWindowPlacement(h: H, placement: &Placement) -> i32;
    fn GetWindowLongW(h: H, index: i32) -> u32;
}
struct Pending {
    win: Win,
    rect: Rect,
    deadline: i64,
}
#[derive(Default)]
pub struct Manager {
    saved: HashMap<Target, Placement>,
    pending: Option<Pending>,
}
fn layout(mut r: Rect, op: u8, split: i32, gap: i32) -> Rect {
    let g = gap.clamp(0, 32);
    r.l += g;
    r.t += g;
    r.r -= g;
    r.b -= g;
    let x = r.l + (r.w() - g) * split.clamp(30, 70) / 100;
    let y = r.t + (r.h() - g) / 2;
    if matches!(op, 0 | 2 | 4) {
        r.r = x;
    }
    if matches!(op, 1 | 3 | 5) {
        r.l = x + g;
    }
    if op == 2 || op == 3 {
        r.b = y;
    }
    if op == 4 || op == 5 {
        r.t = y + g;
    }
    if op == 6 {
        let dx = r.w() / 9;
        let dy = r.h() / 10;
        r.l += dx;
        r.t += dy;
        r.r -= dx;
        r.b -= dy;
    }
    r
}
pub fn desktop() -> bool {
    use windows::Win32::{
        System::Com::*,
        UI::Shell::{IShellDispatch4, Shell},
    };
    unsafe {
        let shell: windows::core::Result<IShellDispatch4> =
            CoCreateInstance(&Shell, None, CLSCTX_ALL);
        shell.and_then(|s| s.ToggleDesktop()).is_ok()
    }
}
impl Manager {
    pub fn finish(&mut self, now: i64) {
        let Some(p) = self.pending.take() else {
            return;
        };
        let win = &p.win;
        if !win.call(0, 0) || now >= p.deadline {
            return;
        }
        unsafe {
            if iconic(win.h) || IsZoomed(win.h) != 0 {
                self.pending = Some(p);
                return;
            }
            let mut r = p.rect;
            let old = bounds(win.h);
            let mut visual = Rect::default();
            if DwmGetWindowAttribute(win.h, 9, (&mut visual as *mut Rect).cast(), 16) == 0 {
                r.l -= (visual.l - old.l).clamp(0, 20);
                r.r += (old.r - visual.r).clamp(0, 20);
                r.t -= (visual.t - old.t).clamp(0, 20);
                r.b += (old.b - visual.b).clamp(0, 20);
            }
            // NOZORDER, NOACTIVATE, ASYNCWINDOWPOS, NOOWNERZORDER
            SetWindowPos(win.h, 0, r.l, r.t, r.w(), r.h(), 0x4214);
        }
    }
}
impl App {
    pub fn place_window(&mut self, h: H, pid: u32, op: u8) {
        let w = Win {
            h,
            pid,
            title: String::new(),
        };
        if op > 9
            || !self.ui.cfg.on("WinControls")
            || !self.ui.apps.running.iter().any(|id| {
                self.ui.apps.entries[id]
                    .windows
                    .iter()
                    .any(|v| v.h == h && v.pid == pid)
            })
            || !w.call(0, 0)
        {
            self.toast("Окно уже закрыто");
            return;
        }
        self.manager.pending = None;
        let mut prev = Placement {
            size: std::mem::size_of::<Placement>() as u32,
            ..Default::default()
        };
        if unsafe { GetWindowPlacement(h, &mut prev) } == 0 {
            self.toast("Размещение недоступно");
            return;
        }
        let key = (h, pid);
        if op == 9 {
            if let Some(mut orig) = self.manager.saved.get(&key).copied() {
                orig.flags |= 4;
                if unsafe { SetWindowPlacement(h, &orig) } != 0 {
                    self.manager.saved.remove(&key);
                    self.dismiss();
                } else {
                    self.toast("Не удалось вернуть окно");
                }
            } else {
                self.toast("У окна нет сохранённого положения");
            }
            return;
        }
        if unsafe { GetWindowLongW(h, -16) } & 0x40000 == 0 {
            self.toast("Размер этого окна фиксирован");
            return;
        }
        let id = unsafe { MonitorFromWindow(h, 2) };
        let mut screen = monitor(id).unwrap_or(self.ui.screen);
        if op == 8 {
            let screens = monitors();
            if screens.len() < 2 {
                self.toast("Подключён один монитор");
                return;
            }
            let at = screens.iter().position(|(m, _)| *m == id).unwrap_or(0);
            screen = screens[(at + 1) % screens.len()].1;
        }
        self.manager
            .saved
            .retain(|&(wnd, owner), _| crate::platform::pid(wnd) == owner);
        self.manager.saved.entry(key).or_insert(prev);
        self.dismiss();
        if op == 7 {
            unsafe {
                ShowWindowAsync(h, 3);
            }
            return;
        }
        let mut work = screen.work;
        if screen.bounds == self.ui.screen.bounds {
            work.t = work.t.max(self.ui.top());
        }
        let rect = layout(
            work,
            if op == 8 { 6 } else { op },
            self.ui.cfg.p("WindowSplit"),
            self.ui.cfg.p("WindowGap"),
        );
        if prev.cmd != 1 {
            unsafe {
                ShowWindowAsync(h, 9);
            }
        }
        self.manager.pending = Some(Pending {
            win: w,
            rect,
            deadline: time() + 1000,
        });
        self.manager.finish(time());
    }
}
impl Ui {
    pub fn window_list(&self, f: &mut Frame, t: Palette) {
        let wins = self
            .apps
            .running
            .iter()
            .flat_map(|id| self.apps.entries[id].windows.iter())
            .collect::<Vec<_>>();
        let pages = wins.len().div_ceil(4).max(1);
        let page = self.hub.page.min(pages - 1);
        let visible = &wins[page * 4..((page + 1) * 4).min(wins.len())];
        let selected = self
            .hub
            .target
            .and_then(|id| visible.iter().copied().find(|w| (w.h, w.pid) == id))
            .or_else(|| visible.iter().copied().find(|v| v.h == self.apps.fg))
            .or_else(|| visible.first().copied());
        pager(
            f,
            t,
            &format!("Открытые окна  ·  {}", wins.len()),
            page,
            pages,
        );
        for (i, w) in wins.iter().skip(page * 4).take(4).enumerate() {
            let y = 165 + i as i32 * 43;
            let active = selected.is_some_and(|v| v.h == w.h);
            let bg = if active { t.ac } else { t.mid };
            let ink = if active { t.ink } else { t.text };
            f.c.card(26, y, 460, 39, 17, bg);
            f.c.text(&w.title, 42, y, 316, 39, 14, ink, 1, 0);
            f.hit(26, y, 336, 39, Act::Manage(w.h, w.pid));
            for (j, (g, op, tip)) in [
                (0xe8a7, 4, "Перейти к окну"),
                (0xe921, 2, "Свернуть"),
                (0xe711, 5, "Закрыть окно"),
            ]
            .into_iter()
            .enumerate()
            {
                f.sym(
                    365 + j as i32 * 39,
                    y + 3,
                    33,
                    0,
                    ink,
                    g,
                    14,
                    Act::Win(w.h, w.pid, op),
                );
                f.hint(tip);
            }
        }
        if let Some(w) = selected.filter(|_| self.cfg.on("WinControls")) {
            let ops = [
                (0, "Слева"),
                (1, "Справа"),
                (6, "Центр"),
                (7, "Развернуть"),
                (9, "Вернуть"),
                (2, "↖"),
                (3, "↗"),
                (4, "↙"),
                (5, "↘"),
                (8, "Экран →"),
            ];
            for (i, (op, label)) in ops.iter().enumerate() {
                let a = Act::Place(w.h, w.pid, *op);
                let x = 26 + (i as i32 % 5) * 93;
                let y = 346 + (i as i32 / 5) * 43;
                if *op == 8 && self.screens.len() < 2 {
                    f.btn(x, y, 88, 37, 17, t.tile, t.ac, "Стол", 13, Act::ShowDesk);
                } else {
                    f.btn(
                        x,
                        y,
                        88,
                        37,
                        17,
                        if self.hover == a { t.mid } else { t.tile },
                        t.ac,
                        label,
                        if i >= 5 && i < 9 { 18 } else { 13 },
                        a,
                    );
                }
            }
        } else {
            if wins.is_empty() {
                f.c.text("Нет открытых окон", 26, 217, 460, 65, 20, t.faint, 0, 1);
            }
            f.btn(
                26,
                365,
                460,
                53,
                22,
                t.mid,
                t.ac,
                "Показать рабочий стол",
                15,
                Act::ShowDesk,
            );
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adjacent_and_quarters() {
        let s = Rect {
            l: -1920,
            t: 40,
            r: 0,
            b: 1080,
        };
        for gap in [0, 6, 32] {
            for pct in [30, 50, 70] {
                let a = layout(s, 0, pct, gap);
                let b = layout(s, 1, pct, gap);
                assert_eq!(a.r + gap, b.l);
                assert_eq!(b.r, -gap);
                assert!(a.t >= 40);
                let c = layout(s, 2, pct, gap);
                let d = layout(s, 4, pct, gap);
                assert_eq!(c.b + gap, d.t);
                assert_eq!(d.b, a.b);
            }
        }
    }
}
