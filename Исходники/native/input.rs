use crate::{
    app::*, catalog::Win, config::*, layout, platform::*, services::*, shell as tray,
    update::profile, view::*,
};
use std::fs;
fn encode(items: &[(usize, layout::Tile)], pos: &[i32]) -> String {
    items
        .iter()
        .zip(pos)
        .map(|((id, t), n)| format!("{}:{}:{}:{}", id, t.w, t.h, n))
        .collect::<Vec<_>>()
        .join(",")
}
impl App {
    fn cancel_drag(&mut self) {
        if let Some(d) = self.drag.take() {
            if matches!(d.hit.a, Act::Drag(..)) {
                self.ui.tile_flow.held = None;
                self.ui.cfg.layout = d.original;
                self.dirty[SHADE] = true;
            }
            unsafe {
                ReleaseCapture();
            }
        }
        self.ui.pressed = Act::None;
        self.ui.insert = None;
        self.ui.startup.drop_hint = None;
        self.dirty[START] = true;
        self.dragged = false;
        self.dirty[DOCK] = true;
    }
    fn gesture(&self, d: &Press, now: i64) -> bool {
        now - d.start >= self.ui.cfg.p("Hold") as i64
    }
    pub fn drag_move(&mut self, p: Pt, now: i64) {
        let Some(d) = self.drag.clone() else {
            return;
        };
        let Some(f) = &self.frame[d.panel] else {
            return;
        };
        let (x, _) = f.local(p);
        let (dx, dy) = (p.x - d.pt.x, p.y - d.pt.y);
        let delta = dx.abs().max(dy.abs());
        let r = d.hit.r;
        match d.hit.a {
            Act::StartOp(crate::start::Action::Scroll) => {
                let y = f.local(p).1;
                let next = crate::start::drag_offset(f.scroll, d.opts.0, y);
                if self.ui.scroll[START] != next {
                    self.ui.scroll[START] = next;
                    self.dirty[START] = true;
                }
            }
            Act::BoardDrag(resize) => {
                if delta > 3 || self.dragged {
                    self.dragged = true;
                    let b = self.ui.area();
                    let k = self.ui.dpi;
                    if resize {
                        let value = ((p.x - d.opts.0) as f32 * 100. / (k * 316.)) as i32;
                        self.ui.cfg.set("BoardSize", value);
                    } else {
                        let sx = (b.w() - f.c.w).max(1);
                        let sy = (b.b - self.ui.top() - f.c.h).max(1);
                        self.ui.cfg.set("BoardX", (d.opts.0 + dx - b.l) * 100 / sx);
                        self.ui
                            .cfg
                            .set("BoardY", (d.opts.1 + dy - self.ui.top()) * 100 / sy);
                    }
                    self.changed("Board");
                }
            }
            Act::Range(key, step) => {
                let (_, _, lo, hi) = *BOUNDS.iter().find(|a| a.0 == key).unwrap();
                let n = lo
                    + step
                        * (((x - r.l - 4).clamp(0, 244) * (hi - lo) + step * 122) / (244 * step));
                if n != self.ui.cfg.p(key) {
                    self.ui.cfg.set(key, n);
                    self.changed(key);
                }
            }
            Act::Slider(light) => {
                let n = (((x - r.l) * 100 + r.w() / 2) / r.w()).clamp(0, 100);
                if light {
                    self.ui.light = n;
                } else if n != self.ui.vol {
                    (self.ui.vol, self.ui.mute) = volume(Some(n), false);
                }
                self.dirty[SHADE] = true;
            }
            Act::Move => {
                self.ui.opts_pos = Some((d.opts.0 + dx, d.opts.1 + dy));
                self.dirty[OPTIONS] = true;
            }
            Act::Dock(_) | Act::Launch(_) if d.panel == DOCK || d.panel == START => {
                if self.gesture(&d, now) && (delta >= 5 || self.dragged) {
                    self.dragged = true;
                    if let Act::Launch(ref id) = d.hit.a {
                        let hint = self.start_drag(p, id);
                        if self.ui.startup.drop_hint != hint {
                            self.ui.startup.drop_hint = hint;
                            self.dirty[START] = true;
                        }
                    }
                    if let Some(dock) = &self.frame[DOCK] {
                        let (x, y) = dock.local(p);
                        let next = if (0..90).contains(&y)
                            && (0..dock.c.w).contains(&(sc(x, dock.k)))
                        {
                            let pitch = 42 + self.ui.cfg.p("Space");
                            let dx = (x - self.ui.dock_flow.origin).max(0);
                            let internal =
                                matches!(&d.hit.a,Act::Dock(id) if self.ui.cfg.pins.contains(id));
                            let bias = if internal { 0 } else { pitch / 2 };
                            Some(
                                (self.ui.offset + ((dx + bias) / pitch) as usize)
                                    .min(self.ui.cfg.pins.len()),
                            )
                        } else {
                            None
                        };
                        if self.ui.insert != next {
                            self.ui.insert = next;
                            self.dirty[DOCK] = true;
                        }
                    }
                }
            }
            Act::Drag(pick, resize) => {
                self.ui.chosen = pick;
                if delta < 3 && self.ui.cfg.layout == d.original && self.ui.tile_flow.held.is_none()
                {
                    return;
                }
                let Some(mut tiles) = parse_tiles(&d.original) else {
                    return;
                };
                if d.pos.len() != tiles.len() || pick >= tiles.len() {
                    return;
                }
                let (k, _, _, height) = self.ui.edit_dims();
                let k = f.k * k;
                let fx = if !resize || d.opts.0 != 0 {
                    dx as f32 / (84. * k)
                } else {
                    0.
                };
                let fy = if !resize || d.opts.1 != 0 {
                    dy as f32 / (height as f32 * k)
                } else {
                    0.
                };
                let dc = fx.round() as i32;
                let dr = fy.round() as i32;
                for ((_, t), n) in tiles.iter_mut().zip(&d.pos) {
                    t.at = *n;
                }
                let mut target = tiles[pick].1;
                let mut cx = target.at % 4;
                let mut cy = target.at / 4;
                if resize {
                    let held = Some((
                        pick,
                        (target.w as f32 + fx).clamp(1., 4.),
                        (target.h as f32 + fy).clamp(1., 2.),
                    ));
                    if self.ui.tile_flow.held != held {
                        self.ui.tile_flow.held = held;
                        self.dirty[SHADE] = true;
                    }
                    target.w = (target.w + dc).clamp(1, 4);
                    target.h = (target.h + dr).clamp(1, 2);
                } else {
                    cx += dc;
                    cy += dr;
                }
                cx = cx.clamp(0, 4 - target.w);
                cy = cy.clamp(
                    0,
                    (d.pos.iter().max().copied().unwrap_or(0) / 4 + 2).min(126),
                );
                let rows = self.ui.slots / 4;
                if cy % rows + target.h > rows {
                    cy += if dr > 0 && !resize { 1 } else { -1 };
                }
                target.at = 4 * cy + cx;
                let list = tiles.iter().map(|i| i.1).collect::<Vec<_>>();
                let before = tiles[pick].1;
                if target.at == before.at && target.w == before.w && target.h == before.h {
                    if self.ui.cfg.layout != d.original {
                        self.ui.cfg.layout = d.original;
                        self.dirty[SHADE] = true;
                    }
                    return;
                }
                let placement = if resize {
                    layout::resize(&list, self.ui.slots, pick, target)
                } else {
                    layout::arrange(&list, self.ui.slots, pick as i32, target)
                };
                if let Some(pos) = placement {
                    tiles[pick].1 = target;
                    let next = encode(&tiles, &pos);
                    if next != self.ui.cfg.layout {
                        self.ui.cfg.layout = next;
                        self.dirty[SHADE] = true;
                    }
                }
            }
            _ => {}
        }
    }
    pub(crate) fn press(&mut self, i: usize, p: Pt) {
        if self.show[MENU] && i != MENU {
            self.set(MENU, false);
        }
        if i != CHOICE {
            self.set(CHOICE, false);
        }
        if i != SHADE && i != MENU && i != BAR && i != OPTIONS && i != DOCK {
            self.set(SHADE, false);
        }
        if i == OPTIONS {
            self.ui.field = 0;
            if self.show[SHADE] {
                self.set(SHADE, false);
            }
            self.set(START, false);
            self.dirty[i] = true;
        }
        let Some(hit) = self.hit(i, p) else {
            return;
        };
        if i == HUB {
            self.ui.hub.peek = false;
            self.focus = Some(HUB);
        }
        if i != HUB && i != CAP && i != BOARD {
            if hit.a != Act::Hub(4) {
                self.set(HUB, false);
            }
        }
        if i == DOCK {
            self.last_use = time();
        }
        let fg = foreground();
        let fg = if fg == 0 || self.hwnd.contains(&fg) {
            self.ui.apps.fg
        } else {
            fg
        };
        let f = self.frame[i].as_ref().unwrap();
        let opts = if matches!(hit.a, Act::StartOp(crate::start::Action::Scroll)) {
            (
                crate::start::drag_anchor(f.scroll, self.ui.scroll[START], f.local(p).1),
                0,
            )
        } else if matches!(hit.a, Act::Drag(_, true)) {
            (
                i32::from(hit.r.h() + 2 >= hit.r.w()),
                i32::from(hit.r.w() + 2 >= hit.r.h()),
            )
        } else {
            (f.x, f.y)
        };
        let pos = if matches!(hit.a, Act::Drag(..)) {
            self.ui.positions()
        } else {
            Vec::new()
        };
        self.ui.pressed = hit.a.clone();
        self.dragged = false;
        self.drag = Some(Press {
            panel: i,
            hit,
            pt: p,
            start: time(),
            fg,
            original: self.ui.cfg.layout.clone(),
            pos,
            opts,
        });
        unsafe {
            SetCapture(self.hwnd[i]);
        }
        self.set(TIP, false);
        self.dirty[i] = true;
        self.drag_move(p, time());
    }
    pub(crate) fn release(&mut self, p: Pt) {
        self.drag_move(p, time());
        let Some(d) = self.drag.take() else {
            return;
        };
        unsafe {
            ReleaseCapture();
        }
        let i = d.panel;
        self.ui.pressed = Act::None;
        self.dirty[i] = true;
        if self.dragged {
            if let (Act::Launch(id), Some((dest, join, after))) =
                (&d.hit.a, self.ui.startup.drop_hint.take())
            {
                self.ui.startup.book.drop_at(id, &dest, join, after);
                self.ui.insert = None;
                self.store_start();
                self.ui.filter();
                self.dirty[START] = true;
            } else if matches!(&d.hit.a,Act::Launch(id) if id.starts_with("group|")||id.starts_with("web|")||id.starts_with("doc|"))
            {
                self.ui.insert = None;
            } else if let (Act::Dock(id) | Act::Launch(id), Some(at)) =
                (d.hit.a, self.ui.insert.take())
            {
                let pins = &mut self.ui.cfg.pins;
                pins.retain(|k| k != &id);
                pins.insert(at.min(pins.len()), id);
                self.changed("PinnedFirst");
                self.set(START, false);
            }
            self.dragged = false;
            self.dirty[DOCK] = true;
            return;
        }
        match d.hit.a {
            Act::Dock(ref id)
                if time() - d.start >= 550 && self.hit(i, p).is_some_and(|v| v.a == d.hit.a) =>
            {
                self.menu(id, p)
            }
            Act::Drag(..) => {
                self.ui.tile_flow.held = None;
                if self.ui.cfg.layout != d.original {
                    self.ui.undo.push(d.original);
                    self.changed("layout");
                }
            }
            Act::Slider(true) => {
                let _ = self.send.send(Request::Light(Some(self.ui.light)));
            }
            Act::Range(..) | Act::Slider(false) | Act::Move => {}
            _ => {
                if self.hit(i, p).is_some_and(|h| h.a == d.hit.a) {
                    self.act(i, d.hit.a, d.fg, p);
                }
            }
        }
    }
    fn request(&mut self, w: Win, min: bool) {
        self.dismiss();
        let fg = foreground();
        self.pending = Some((w.clone(), min, time(), fg, false));
        if !w.call(0, 0) {
            self.refresh = 0;
            return;
        }
        if min {
            w.call(2, 0);
        } else if w.call(4, 0) {
            self.ui.apps.fg = w.h;
        }
        self.refresh = 0;
        self.dirty[DOCK] = true;
    }
    fn select(&mut self, id: String, fg: H) {
        self.ui.apps.scan();
        let Some(e) = self.ui.apps.entries.get(&id) else {
            return;
        };
        let a = e
            .windows
            .iter()
            .position(|w| !iconic(w.h) && w.call(1, fg))
            .map_or(-1, |i| i as i32);
        let (repeat, delta) = self
            .pending
            .as_ref()
            .map_or((false, 0), |(w, _, at, orig, _)| {
                (
                    e.windows.iter().any(|n| n.h == w.h && w.pid == n.pid)
                        && (*orig == fg || fg == 0 || w.call(1, fg)),
                    time() - *at,
                )
            });
        match layout::click(e.windows.len() as i32, a, repeat as i32, delta) {
            -1 => {
                if let Some((w, min, ..)) = self.pending.take() {
                    self.request(w, !min);
                }
            }
            -2 => self.group(id, false),
            -3 => self.launch(&id),
            -4 => self.request(e.windows[0].clone(), false),
            n => self.request(e.windows[n as usize].clone(), true),
        }
    }
    fn group(&mut self, id: String, close: bool) {
        self.dismiss();
        self.ui.group = id;
        self.ui.close_group = close;
        self.ui.scroll[CHOICE] = 0;
        self.open(CHOICE, true);
    }
    fn launch(&mut self, id: &str) {
        if self.ui.startup.book.groups.contains_key(id) {
            self.start_action(
                crate::start::Action::Page(crate::start::Page::Group(id.into())),
                cursor(),
            );
            return;
        }
        if let Some(url) = id.strip_prefix("web|") {
            self.dismiss();
            if !crate::startdata::web(url) || !shell(url) {
                self.toast("Не удалось открыть сайт");
            }
            return;
        }
        if let Some(file) = id.strip_prefix("doc|") {
            self.dismiss();
            if !std::path::Path::new(file).is_absolute() || !shell(file) {
                self.toast("Не удалось открыть файл");
            }
            return;
        }
        if let Some(path) = id.strip_prefix("dir|") {
            if !std::path::Path::new(path).is_absolute() {
                return;
            }
            self.ui.apps.ensure(id);
        }
        if id == crate::suite::FILES {
            self.record_launch(id);
            self.launch_files(0, None);
            return;
        }
        if self.ui.cfg.on("FilesOpen") {
            if let Some(folder) = id.strip_prefix("dir|") {
                self.launch_files(0, Some(folder.into()));
                return;
            }
        }
        self.dismiss();
        let Some(e) = self.ui.apps.entries.get(id) else {
            return;
        };
        let target = &e.launch;
        let path = std::path::Path::new(target);
        let allowed = target.starts_with("shell:AppsFolder\\")
            || path.is_absolute()
                && (path.is_dir() && id.starts_with("dir|")
                    || path.is_file() && target.to_lowercase().ends_with(".exe"));
        if !allowed || !shell(target) {
            self.toast("Не удалось запустить приложение");
        } else {
            self.record_launch(id);
        }
    }
    fn page(&mut self, i: usize, delta: i32) {
        if i == CHOICE {
            self.ui.scroll[i] = (self.ui.scroll[i] + delta).max(0);
        } else {
            let n = 1 + self.ui.positions().into_iter().max().unwrap_or(0) / self.ui.slots;
            self.ui.page = (self.ui.page as i32 + delta).rem_euclid(n) as usize;
        }
        self.dirty[i] = true;
    }
    fn toggle(&mut self, i: usize) {
        if self.show[i] {
            self.set(i, false);
            self.last_use = time();
        } else {
            self.open(i, true);
        }
    }
    fn change(&mut self, k: &'static str, v: i32) {
        if k == "DockSize" && self.moving() {
            let now = time();
            self.ui.dock_flow.zoom =
                Some((self.ui.dock_flow.size(self.ui.cfg.p("DockSize"), now), now));
        }
        self.ui.cfg.set(k, v);
        if self.moving() {
            self.ui.active_switch = Some((k, time()));
        }
        self.changed(k);
    }
    fn appearance(&mut self, mut c: Config) {
        c.pins = self.ui.cfg.pins.clone();
        c.other = self.ui.cfg.other.clone();
        self.ui.cfg = c;
        self.ui.hex = format!("#{:06X}", self.ui.cfg.accent & 0xffffff);
        self.ui.undo.clear();
        self.ui.page = 0;
        self.changed("all");
    }
    fn edit_tiles(&mut self, action: Act) {
        let mut tiles = self.ui.cfg.tiles();
        let mut pos = self.ui.positions();
        let old = self.ui.cfg.layout.clone();
        match action {
            Act::ResetTiles => {
                self.ui.cfg.layout = LAYOUT.into();
                self.ui.chosen = 0;
            }
            Act::Undo => {
                if let Some(prev) = self.ui.undo.pop() {
                    self.ui.cfg.layout = prev;
                    self.changed("layout");
                }
                return;
            }
            Act::Remove if tiles.len() > 1 => {
                let i = self.ui.chosen.min(tiles.len() - 1);
                tiles.remove(i);
                pos.remove(i);
                self.ui.cfg.layout = encode(&tiles, &pos);
            }
            Act::Add(id) => {
                let mut list: Vec<layout::Tile> = tiles.iter().map(|e| e.1).collect();
                for (t, n) in list.iter_mut().zip(&pos) {
                    t.at = *n;
                }
                let new = layout::Tile {
                    w: TILES[id].3,
                    h: 1,
                    at: -1,
                };
                list.push(new);
                if let Some(found) = layout::arrange(&list, self.ui.slots, -1, new) {
                    self.ui.chosen = tiles.len();
                    tiles.push((id, new));
                    self.ui.cfg.layout = encode(&tiles, &found);
                }
            }
            _ => return,
        }
        if old != self.ui.cfg.layout {
            self.ui.undo.push(old);
            self.changed("layout");
        }
    }
    pub fn act(&mut self, i: usize, a: Act, fg: H, p: Pt) {
        use Act::*;
        if i == MENU {
            self.set(MENU, false);
            if self.show[START] {
                self.focus = Some(START);
            }
        }
        match a {
            StartOp(o) => self.start_action(o, p),
            Field(3) if i == START => {
                self.focus = Some(START);
                self.ui.startup.selected_text = false;
                self.dirty[START] = true;
            }
            Manage(h, pid) => {
                self.ui.hub.target = Some((h, pid));
                self.ui.hub.tab = 4;
                self.ui.hub.page = self
                    .ui
                    .apps
                    .running
                    .iter()
                    .flat_map(|id| self.ui.apps.entries[id].windows.iter())
                    .position(|w| w.h == h)
                    .unwrap_or(0)
                    / 4;
                self.open(HUB, true);
            }
            Place(h, pid, op) => self.place_window(h, pid, op),
            ShowDesk => {
                self.dismiss();
                if !crate::manager::desktop() {
                    self.toast("Рабочий стол недоступен");
                }
            }
            Reveal(path) => {
                self.dismiss();
                if let Ok(exe) = std::env::current_exe() {
                    let _ = std::process::Command::new(exe)
                        .arg("--select")
                        .arg(path)
                        .spawn();
                }
            }
            ActiveMenu => self.menu("@active", p),
            OldProfile(old) => self.old_profile(old),
            Hub(tab) => {
                if (i == CAP || i == DOCK) && self.show[HUB] && !self.ui.hub.peek {
                    self.set(HUB, false);
                    self.ui.hub.wait = -1;
                } else {
                    self.ui.hub.page = 0;
                    self.ui.hub.target = Option::None;
                    self.ui.hub.tab = if tab > 3 {
                        self.ui.cfg.p("IslandStart") as usize
                    } else {
                        tab
                    };
                    self.open(HUB, true);
                }
            }
            IslandAction(cmd) => self.island_action(cmd),
            Files(mode) => self.launch_files(mode, Option::None),
            OpenPath(path) => self.launch_files(0, Some(path)),
            Bin => {
                self.dismiss();
                if !shell("shell:RecycleBinFolder") {
                    self.toast("Корзина недоступна");
                }
            }
            Start => {
                if self.show[START] {
                    self.dismiss();
                } else {
                    self.toggle(START);
                }
            }
            Shade => self.toggle(SHADE),
            Options => self.open(OPTIONS, true),
            Exit => self.close = true,
            Close => self.set(i, false),
            Min => unsafe {
                ShowWindow(self.hwnd[i], 6);
            },
            Menu => {}
            Power => self.menu("@power", p),
            Page(n) => self.page(i, n),
            DockPage(n) => {
                self.ui.offset = (self.ui.offset as i32 + n).max(0) as usize;
                self.dirty[DOCK] = true;
            }
            Dock(id) => self.select(id, fg),
            Launch(id) => self.launch(&id),
            Group(id) => self.group(id.trim_start_matches('!').to_owned(), id.starts_with('!')),
            Win(h, pid, op) => {
                let w = crate::catalog::Win {
                    h,
                    pid,
                    title: String::new(),
                };
                if op == 5 {
                    self.dismiss();
                    if !w.call(5, 0) {
                        self.toast("Не удалось закрыть окно");
                    }
                } else {
                    self.request(w, op == 2);
                }
            }
            Pin(id, dir) => {
                self.ui.apps.ensure(&id);
                let pins = &mut self.ui.cfg.pins;
                if let Some(n) = pins.iter().position(|x| x == &id) {
                    if dir == 0 {
                        pins.remove(n);
                    } else {
                        let j = (n as i32 + dir).clamp(0, pins.len() as i32 - 1);
                        pins.swap(n, j as usize);
                    }
                } else {
                    pins.push(id);
                }
                self.ui.offset = 0;
                self.changed("PinnedFirst");
            }
            Folder => self.pick_file(false, true),
            Login => {
                let on = !self.ui.login;
                if self.set_login(on) {
                    self.ui.active_switch = Some(("Login", time()));
                }
            }
            Tray => {
                if self.qa {
                    return;
                }
                if self.tray.active() {
                    self.retry_tray = 0;
                    tray::consent(false);
                    self.tray.release();
                    self.ui.tray = false;
                    self.toast("Панель задач Windows возвращена");
                } else if self.retry_tray != 0 {
                    self.retry_tray = 0;
                    tray::consent(false);
                    self.ui.tray = false;
                } else if self.tray.start(self.monitor_id()) {
                    tray::consent(true);
                    self.ui.tray = true;
                } else {
                    self.toast("Не удалось безопасно скрыть панель Windows");
                }
                self.sync();
            }
            Uri(s) => {
                self.dismiss();
                shell(&format!("ms-settings:{s}"));
            }
            Section(n) => {
                self.ui.section = n;
                self.ui.field = 0;
                self.ui.scroll[OPTIONS] = 0;
                self.dirty[OPTIONS] = true;
            }
            Set(k, v) => self.change(k, v),
            Toggle(k) => self.change(k, (!self.ui.cfg.on(k)) as i32),
            Accent(c) => {
                self.ui.cfg.accent = c;
                self.ui.hex = format!("#{:06X}", c & 0xffffff);
                self.ui.field = 0;
                self.changed("accent");
            }
            Field(n) => {
                self.ui.field = n;
                self.dirty[OPTIONS] = true;
            }
            Apply => {
                if self.ui.section == 7 {
                    self.ui
                        .channel
                        .configure(&self.ui.repo, self.ui.channel.auto);
                    self.ui.repo = self.ui.channel.repo.clone();
                } else {
                    let s = self.ui.hex.trim().trim_start_matches('#');
                    if let Some(c) = u32::from_str_radix(s, 16).ok().filter(|_| s.len() == 6) {
                        self.act(i, Accent(0xff000000 | c), fg, p);
                    } else {
                        self.toast("Укажите шесть цифр HEX");
                    }
                }
                self.ui.field = 0;
                self.dirty[OPTIONS] = true;
            }
            Auto => {
                self.ui
                    .channel
                    .configure(&self.ui.channel.repo.clone(), !self.ui.channel.auto);
                self.ui.active_switch = Some(("Auto", time()));
                self.dirty[OPTIONS] = true;
            }
            Update => {
                self.ui.channel.check();
                self.dirty[OPTIONS] = true;
            }
            Display(n) => {
                if let Some((_, m)) = self.ui.screens.get(n) {
                    let enabled = self.tray.active();
                    self.tray.release();
                    self.bar.release();
                    self.ui.cfg.screen = m.name();
                    self.ui.opts_pos = Option::None;
                    self.changed("screen");
                    if enabled {
                        self.ui.tray = self.tray.start(self.monitor_id());
                        self.sync();
                    }
                }
            }
            Preset(n) => {
                let mut c = Config::default();
                c.screen = self.ui.cfg.screen.clone();
                if n == 1 {
                    for (k, v) in [
                        ("Height", 530),
                        ("DockSize", 80),
                        ("ClockSize", 65),
                        ("Width", 300),
                        ("Space", 8),
                        ("Columns", 6),
                        ("StartSize", 90),
                    ] {
                        c.set(k, v);
                    }
                }
                if n == 2 {
                    c.accent = 0xffabe0ff;
                    c.set("Theme", 2);
                    c.set("Clock", 1);
                    c.set("ClockDark", 0);
                    c.set("Media", 1);
                }
                self.appearance(c);
            }
            File(save) => self.pick_file(save, false),
            Revert => self.appearance(self.baseline.clone()),
            Standard => {
                self.change("Width", 390);
                self.change("Height", 555);
                self.change("Scale", 100);
                self.change("Inset", 0);
                self.change("Top", 0);
            }
            Clear => self.start_reset(),
            Tile(id) => {
                if id == 4 {
                    self.change("Theme", if self.ui.cfg.p("Theme") == 2 { 0 } else { 2 });
                } else if id == 8 {
                    self.dismiss();
                    shell("ms-screenclip:");
                } else {
                    self.act(i, Uri(TILES[id].2), fg, p);
                }
            }
            Edit => {
                if !self.show[SHADE] {
                    self.open(SHADE, true);
                }
                self.ui.scroll[SHADE] = 0;
                self.ui.tile_flow = Default::default();
                self.ui.editing = true;
                self.dirty[SHADE] = true;
            }
            Save | Back => {
                self.ui.tile_flow = Default::default();
                self.ui.editing = false;
                self.ui.scroll[SHADE] = 0;
                self.changed("layout");
            }
            Undo | ResetTiles | Add(_) | Remove => self.edit_tiles(a),
            ScrollMore => {
                if let Some(f) = &self.frame[SHADE] {
                    self.ui.scroll[SHADE] = if self.ui.scroll[SHADE] > 0 {
                        0
                    } else {
                        f.scroll
                    };
                    self.dirty[SHADE] = true;
                }
            }
            Play(n) => {
                let n = if n == 1000 {
                    if let Some(f) = &self.frame[SHADE] {
                        let x = f.local(p).0;
                        f.point(p).map_or(1000, |h| {
                            1000 + ((x - h.r.l) * 1000 / h.r.w().max(1)).clamp(0, 1000)
                        })
                    } else {
                        1000
                    }
                } else {
                    n
                };
                let _ = self.send.send(Request::Player(n));
            }
            Mute => {
                (self.ui.vol, self.ui.mute) = volume(Option::None, true);
                self.dirty[SHADE] = true;
            }
            _ => {}
        }
    }
    pub fn pick_file(&mut self, save: bool, folder: bool) {
        if self.picker.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.picker = Some(rx);
        let pin = self.ui.startup.pick;
        std::thread::spawn(move || {
            unsafe {
                RoInitialize(0);
            }
            let path = choose_file(save, folder, pin);
            let _ = tx.send((path, save, folder));
        });
    }
    pub fn check_file(&mut self) {
        let Some(rx) = &self.picker else {
            return;
        };
        let result = match rx.try_recv() {
            Ok(v) => v,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(_) => {
                self.picker = None;
                return;
            }
        };
        self.picker = None;
        if std::mem::take(&mut self.ui.startup.pick) {
            if let (Some(path), _, folder) = result {
                let id = format!("{}|{path}", if folder { "dir" } else { "doc" });
                if !self.ui.startup.book.pinned(&id) && !self.ui.apps.system(&id) {
                    self.ui.startup.book.toggle(&id);
                    self.store_start();
                }
            }
            self.open(START, true);
            self.ui.startup.page = crate::start::Page::Home;
            return;
        }
        let (Some(path), save, folder) = result else {
            return;
        };
        if folder {
            let id = format!("dir|{path}");
            self.ui.apps.ensure(&id);
            if !self.ui.cfg.pins.contains(&id) {
                self.ui.cfg.pins.push(id);
                self.changed("PinnedFirst");
            }
        } else if save {
            if write(
                std::path::Path::new(&path),
                self.ui.cfg.serialize(true).as_bytes(),
            )
            .is_err()
            {
                self.toast("Не удалось сохранить профиль");
            }
        } else if let Some(c) = fs::read_to_string(&path)
            .ok()
            .filter(|s| s.len() < 32768)
            .and_then(|s| Config::parse(&s, true))
        {
            self.appearance(c);
        } else {
            self.toast("Неверный формат профиля");
        }
    }
    fn text(&mut self, i: usize, s: &str, delete: bool) {
        if i == START {
            let selected = std::mem::take(&mut self.ui.startup.selected_text);
            if let Some((_, v)) = &mut self.ui.startup.editing {
                if selected {
                    v.clear();
                }
                if delete {
                    if !selected {
                        v.pop();
                    }
                } else {
                    v.extend(
                        s.chars()
                            .filter(|v| !v.is_control())
                            .take(28usize.saturating_sub(v.chars().count())),
                    );
                }
                self.dirty[START] = true;
                return;
            }
            if selected {
                self.ui.query.clear();
            }
        }
        let opts = i == OPTIONS;
        let (buffer, n) = if i == HUB && self.ui.hub.tab == 2 && self.ui.hub.typing {
            (&mut self.ui.hub.draft, 180)
        } else if i == START {
            (&mut self.ui.query, 512)
        } else if opts && self.ui.field == 1 {
            (&mut self.ui.hex, 7)
        } else if opts && self.ui.field == 2 {
            (&mut self.ui.repo, 162)
        } else {
            return;
        };
        if delete {
            buffer.pop();
        } else {
            let remaining = n - buffer.chars().count().min(n);
            buffer.extend(s.chars().filter(|c| !c.is_control()).take(remaining));
        }
        if i == START {
            self.ui.startup.keyboard = true;
            if self.ui.query.is_empty() {
                self.ui.startup.tab = 0;
            }
            self.ui.filter();
            self.request_search();
        }
        self.dirty[i] = true;
    }
    fn keyboard(&mut self, i: usize, k: usize) {
        if i == START && self.drag.is_none() && self.start_keyboard(k) {
            return;
        }
        if i == MENU && self.menu_keyboard(k) {
            return;
        }
        if i == HUB {
            if k == 27 {
                self.set(HUB, false);
                self.ui.hub.wait = -1;
                return;
            }
            if k == 9 {
                self.ui.hub.tab = (self.ui.hub.tab + 1) % 5;
                self.dirty[HUB] = true;
                return;
            }
            if k == 13 && self.ui.hub.tab == 2 {
                self.island_action(crate::island::Action::Commit);
                return;
            }
            if key(17) && k == 65 {
                self.ui.hub.draft.clear();
                self.dirty[HUB] = true;
                return;
            }
        }
        if key(17) && k == 0x56 {
            self.text(i, &paste(), false);
            return;
        }
        if key(17) && k == 65 {
            if self.ui.field == 1 {
                self.ui.hex.clear();
            } else if self.ui.field == 2 {
                self.ui.repo.clear();
            }
            self.dirty[i] = true;
            return;
        }
        let act = match k {
            27 => {
                if self.drag.is_some() {
                    self.cancel_drag();
                } else if self.show[MENU] {
                    self.set(MENU, false);
                } else if self.show[SHADE] && self.ui.editing {
                    self.act(SHADE, Act::Back, 0, cursor());
                } else if self.show[START] || self.show[SHADE] || self.show[CHOICE] {
                    self.dismiss();
                } else if i == OPTIONS {
                    self.set(OPTIONS, false);
                }
                return;
            }
            113 => Act::Shade,
            114 => Act::Start,
            115 => Act::Options,
            13 if i == OPTIONS && self.ui.field > 0 => Act::Apply,
            8 => {
                self.text(i, "", true);
                return;
            }
            9 if i == OPTIONS => Act::Section((self.ui.section + 1) % 10),
            119 => {
                let p = profile().join(format!("Pixel-{}-{}.png", TITLES[i], time()));
                if self.frame[i].as_ref().is_some_and(|f| f.c.png(&p)) {
                    self.toast("Снимок сохранён");
                }
                return;
            }
            _ => return,
        };
        self.act(i, act, foreground(), cursor());
    }
    pub fn event(&mut self, e: Event) {
        let Some(i) = self.hwnd.iter().position(|&h| h == e.h) else {
            return;
        };
        let mut p = cursor();
        if i == START && matches!(e.msg, 0x201 | 0x205 | 0x100 | 0x102) {
            self.ui.startup.wheel.clear();
        }
        if matches!(e.msg, 0x201 | 0x202 | 0x205) {
            let r = bounds(e.h);
            p.x = r.l + (e.lp as i16) as i32;
            p.y = r.t + ((e.lp >> 16) as i16) as i32;
        }
        match e.msg {
            0x8054 if i == DOCK && class(e.wp as H) == pixel_files::WINDOW_CLASS => {
                let sender = e.wp as H;
                if !self.ui.cfg.on("IslandFiles") {
                    return;
                }
                let mut change = false;
                let phase = e.lp >> 8;
                let pct = e.lp & 255;
                if (1..=3).contains(&phase) && pct <= 100 {
                    let job = crate::island::FileActivity {
                        h: sender,
                        pid: pid(sender),
                        kind: phase as usize,
                        pct: pct as i32,
                        last: time(),
                    };
                    change =
                        !self.ui.hub.transfer.is_some_and(|v| {
                            v.h == sender && v.pct == job.pct && v.kind == job.kind
                        });
                    self.ui.hub.transfer = Some(job);
                } else if self.ui.hub.transfer.is_some_and(|v| v.h == sender) {
                    self.ui.hub.transfer = None;
                    change = true;
                }
                if change {
                    for n in [HUB, CAP, DOCK] {
                        self.dirty[n] = true;
                    }
                }
            }
            0x8053 => {
                if let Some(path) = pending_dir() {
                    if i == DOCK {
                        let id = format!("dir|{path}");
                        if !self.ui.cfg.pins.contains(&id) {
                            self.ui.apps.ensure(&id);
                            self.ui.cfg.pins.push(id);
                            self.changed("PinnedFirst");
                        }
                    }
                }
            }
            0x201 => self.press(i, p),
            0x202 => self.release(p),
            0x205 => {
                self.cancel_drag();
                let a = self.hit(i, p).map(|x| x.a);
                match a {
                    Some(Act::Hub(4)) => {
                        self.open(OPTIONS, true);
                        self.act(OPTIONS, Act::Section(8), 0, p);
                    }
                    Some(Act::Dock(id) | Act::Launch(id)) => self.menu(&id, p),
                    _ if i == CAP || i == HUB || i == BOARD => {
                        self.open(OPTIONS, true);
                        self.act(OPTIONS, Act::Section(8), 0, p);
                    }
                    _ if i == DOCK || i == BAR => self.menu("", p),
                    _ => {}
                }
            }
            0x20a => {
                let step = -((e.wp >> 16) as i16 as i32).signum();
                if i == HUB {
                    let cmd = match self.ui.hub.tab {
                        3 => crate::island::Action::Month(step),
                        _ => crate::island::Action::Page(step),
                    };
                    self.island_action(cmd);
                } else if i == BOARD && key(17) {
                    self.change("BoardSize", self.ui.cfg.p("BoardSize") - step * 5);
                } else if key(17) {
                    self.change("Scale", self.ui.cfg.p("Scale") - step * 10);
                } else if i == DOCK {
                    self.act(i, Act::DockPage(step), 0, p);
                } else if let Some(f) = &self.frame[i] {
                    if i == SHADE && f.scroll == 0 && !self.ui.editing {
                        self.page(i, step);
                    } else if i == CHOICE {
                        self.page(i, step);
                    } else {
                        let pos = self.ui.scroll[i];
                        let next = if i == START {
                            if self.drag.is_some() {
                                return;
                            }
                            let line = if self.ui.query.trim().is_empty()
                                && self.ui.startup.page == crate::start::Page::All
                                && self.ui.cfg.p("StartView") == 0
                            {
                                if self.ui.cfg.on("Labels") {
                                    103
                                } else {
                                    82
                                }
                            } else if self.ui.cfg.p("StartView") == 1 {
                                72
                            } else {
                                92
                            };
                            let animate = self.moving();
                            self.ui.startup.keyboard = false;
                            self.hovered_at = time();
                            self.hints = false;
                            let next = self.ui.startup.wheel.wheel(
                                -((e.wp >> 16) as i16 as i32),
                                line,
                                pos,
                                f.scroll,
                                time(),
                                animate,
                            );
                            if self.ui.startup.wheel.running() && self.speed != 15 {
                                self.speed = 15;
                                timer(self.hwnd[DOCK], 15);
                            }
                            self.set(TIP, false);
                            next
                        } else {
                            (pos + step * 63).clamp(0, f.scroll)
                        };
                        if next != pos {
                            self.ui.scroll[i] = next;
                            self.dirty[i] = true;
                        }
                    }
                }
            }
            0x100 => self.keyboard(i, e.wp),
            0x102 => {
                if let Some(ch) = char::from_u32(e.wp as u32) {
                    if !ch.is_control() {
                        self.text(i, &ch.to_string(), false);
                    }
                }
            }
            0x10 => {
                if i == DOCK || i == BAR {
                    self.close = true;
                } else {
                    self.set(i, false);
                }
            }
            0x16 if e.wp != 0 => self.close = true,
            0x8051 => {
                self.refresh = self.refresh.min(time() + 45);
                self.start_host(e.wp as H);
            }
            crate::shortcut::TOGGLE if i == DOCK => self.win_start(false),
            0x1a | 0x7e | 0x2e0 | 0x218 | 0x8052 => {
                if self.layout_at == 0 {
                    self.layout_at = time() + 125;
                }
            }
            0x215 if self.drag.is_some() => self.cancel_drag(),
            _ => {}
        }
    }
}
