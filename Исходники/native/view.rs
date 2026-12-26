use crate::{catalog::*, channel::Channel, config::*, paint::*, platform::*, services::*};
pub const DOCK: usize = 0;
pub const SHADE: usize = 1;
pub const START: usize = 2;
pub const BAR: usize = 3;
pub const CLOCK: usize = 4;
pub const OPTIONS: usize = 5;
pub const MENU: usize = 6;
pub const CHOICE: usize = 7;
pub const TIP: usize = 8;
pub const CAP: usize = 9;
pub const HUB: usize = 10;
pub const BOARD: usize = 11;
pub const COUNT: usize = 12;
pub const TITLES: [&str; COUNT] = [
    "Док",
    "Шторка",
    "Пуск",
    "Панель",
    "Часы",
    "Настройки",
    "Меню",
    "Окна",
    "Подсказка",
    "Островок",
    "Обзор",
    "Виджет",
];
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    Hub(usize),
    Files(usize),
    OpenPath(std::path::PathBuf),
    Bin,
    BoardDrag(bool),
    IslandAction(crate::island::Action),
    ActiveMenu,
    Manage(H, u32),
    Place(H, u32, u8),
    ShowDesk,
    Reveal(std::path::PathBuf),
    OldProfile(bool),
    None,
    Start,
    Shade,
    Options,
    Exit,
    Close,
    Min,
    Move,
    Menu,
    Power,
    Page(i32),
    DockPage(i32),
    Dock(String),
    Launch(String),
    Group(String),
    Win(H, u32, i32),
    Pin(String, i32),
    Folder,
    Tray,
    Uri(&'static str),
    Section(usize),
    Toggle(&'static str),
    Set(&'static str, i32),
    Range(&'static str, i32),
    Accent(C),
    Field(u8),
    Apply,
    Auto,
    Update,
    Display(usize),
    Preset(i32),
    File(bool),
    Revert,
    Standard,
    Clear,
    Slider(bool),
    Tile(usize),
    Edit,
    Back,
    ScrollMore,
    Undo,
    ResetTiles,
    Remove,
    Add(usize),
    Drag(usize, bool),
    Save,
    Play(i32),
    Mute,
}
use Act::*;
#[derive(Clone, Debug)]
pub struct Hit {
    pub r: Rect,
    pub a: Act,
    pub tip: String,
}
pub struct Frame {
    pub c: Canvas,
    pub hits: Vec<Hit>,
    pub x: i32,
    pub y: i32,
    pub k: f32,
    pub thumbs: Vec<(H, Rect)>,
    pub scroll: i32,
    pub clip: Option<Rect>,
}
impl Frame {
    pub fn new(x: i32, y: i32, w: i32, h: i32, k: f32) -> Self {
        Self {
            c: Canvas::new(w, h, k),
            hits: vec![],
            x,
            y,
            k,
            thumbs: vec![],
            scroll: 0,
            clip: Option::None,
        }
    }
    pub fn hit(&mut self, x: i32, y: i32, w: i32, h: i32, a: Act) {
        let mut r = Rect {
            l: x,
            t: y,
            r: x + w,
            b: y + h,
        };
        if let Some(b) = self.clip {
            r.t = r.t.max(b.t);
            r.b = r.b.min(b.b);
            if r.t >= r.b {
                return;
            }
        }
        self.hits.push(Hit {
            r,
            a,
            tip: String::new(),
        });
    }
    pub fn hint(&mut self, s: &str) {
        if let Some(h) = self.hits.last_mut() {
            h.tip = s.into();
        }
    }
    pub fn local(&self, p: Pt) -> (i32, i32) {
        (
            ((p.x - self.x) as f32 / self.k) as i32,
            ((p.y - self.y) as f32 / self.k) as i32,
        )
    }
    pub fn point(&self, p: Pt) -> Option<Hit> {
        let (x, y) = self.local(p);
        self.hits.iter().rev().find(|a| a.r.has(x, y)).cloned()
    }
    pub fn btn(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        r: i32,
        b: C,
        fg: C,
        text: &str,
        size: i32,
        a: Act,
    ) {
        self.c.card(x, y, w, h, r, b);
        self.c.text(text, x, y, w, h, size, fg, 1, 1);
        self.hit(x, y, w, h, a);
    }
    pub fn sym(&mut self, x: i32, y: i32, d: i32, b: C, fg: C, code: u32, size: i32, a: Act) {
        if b != 0 {
            self.c.card(x, y, d, d, d / 2, b);
        }
        self.c.glyph(code, x + d / 2, y + d / 2, size, fg);
        self.hit(x, y, d, d, a);
    }
}
pub fn sc(x: i32, k: f32) -> i32 {
    (x as f32 * k).round() as i32
}
#[derive(Default, Clone, Copy)]
pub struct Tween {
    pub goal: bool,
    pub start: i64,
    pub dur: f32,
    pub from: f32,
    pub alpha: f32,
}
impl Tween {
    pub fn sample(self, now: i64) -> (f32, f32) {
        if self.dur == 0. || now >= self.start + self.dur.ceil() as i64 {
            let v = self.goal as u8 as f32;
            return (v, v);
        }
        let u = ((now - self.start) as f32 / self.dur).clamp(0., 1.);
        if self.goal {
            (
                1. - (1. - self.from) * (1. - u).powi(3),
                1. - (1. - self.alpha) * (1. - u).powi(2),
            )
        } else {
            (self.from * (1. - u.powi(3)), self.alpha * (1. - u * u))
        }
    }
    pub fn set(&mut self, yes: bool, now: i64, ms: i32) {
        let (pos, a) = self.sample(now);
        self.start = now;
        self.from = pos;
        self.alpha = a;
        self.goal = yes;
        self.dur = ms as f32 * (pos - yes as u8 as f32).abs().sqrt();
    }
    pub fn running(self, now: i64) -> bool {
        now < self.start + self.dur.ceil() as i64
    }
}
pub struct Ui {
    pub hub: crate::island::State,
    pub cfg: Config,
    pub apps: Apps,
    pub screen: Monitor,
    pub screens: Vec<(H, Monitor)>,
    pub dpi: f32,
    pub reserved: Option<i32>,
    pub tray: bool,
    pub query: String,
    pub selected: usize,
    pub matches: Vec<String>,
    pub offset: usize,
    pub page: usize,
    pub slots: i32,
    pub editing: bool,
    pub chosen: usize,
    pub undo: Vec<String>,
    pub section: usize,
    pub field: u8,
    pub hex: String,
    pub repo: String,
    pub channel: Channel,
    pub opts_pos: Option<(i32, i32)>,
    pub scroll: [i32; COUNT],
    pub menu_id: String,
    pub at: Pt,
    pub group: String,
    pub close_group: bool,
    pub tip: String,
    pub tip_at: Pt,
    pub toast: bool,
    pub hover: Act,
    pub pressed: Act,
    pub scales: std::collections::HashMap<String, f32>,
    pub active_switch: Option<(&'static str, i64)>,
    pub insert: Option<usize>,
    pub vol: i32,
    pub mute: bool,
    pub light: i32,
    pub online: bool,
    pub bt: bool,
    pub media: Option<Media>,
    pub art: Option<Image>,
    pub artcolor: C,
    pub wave: f32,
}
impl Ui {
    pub fn new(cfg: Config) -> Self {
        let screens = monitors();
        let &(device, screen) = screens
            .iter()
            .find(|s| s.1.name() == cfg.screen)
            .unwrap_or(&screens[0]);
        let mut apps = Apps::default();
        apps.entries
            .insert(crate::suite::FILES.into(), crate::suite::entry());
        for pin in &cfg.pins {
            apps.ensure(pin);
        }
        let channel = Channel::load();
        let repo = channel.repo.clone();
        let hex = format!("#{:06X}", cfg.accent & 0xffffff);
        let (vol, mute) = volume(Option::None, false);
        Self {
            hub: crate::island::State::load(&cfg),
            apps,
            screen,
            screens,
            cfg,
            dpi: scale_for(device),
            reserved: Option::None,
            tray: false,
            query: String::new(),
            selected: 0,
            matches: vec![],
            offset: 0,
            page: 0,
            slots: 16,
            editing: false,
            chosen: 0,
            undo: vec![],
            section: 0,
            field: 0,
            hex,
            repo,
            channel,
            opts_pos: Option::None,
            scroll: [0; COUNT],
            menu_id: String::new(),
            at: Pt::default(),
            group: String::new(),
            close_group: false,
            tip: String::new(),
            tip_at: Pt::default(),
            toast: false,
            hover: None,
            pressed: None,
            scales: Default::default(),
            active_switch: Option::None,
            insert: Option::None,
            vol,
            mute,
            light: -1,
            online: connected(),
            bt: false,
            media: Option::None,
            art: Option::None,
            artcolor: 0xffffd5b9,
            wave: 0.,
        }
    }
    pub fn filter(&mut self) {
        self.matches = self
            .apps
            .search(&self.query, &self.cfg.pins, self.cfg.on("PinnedFirst"));
        self.scroll[START] = 0;
        self.selected = 0;
    }
    pub fn area(&self) -> Rect {
        let mut w = self.screen.work;
        if let Some(y) = self.reserved {
            w.t = y;
        }
        w
    }
    pub fn zoom(&self) -> f32 {
        self.cfg.p("Scale") as f32 * self.dpi / 100.
    }
    pub fn scale(&self) -> f32 {
        let w = self.area();
        self.zoom()
            .min(w.h() as f32 / 790.)
            .min(w.w() as f32 / 570.)
    }
    pub fn bar_factor(&self) -> f32 {
        self.zoom()
            .clamp(self.dpi * 0.8, self.dpi * 1.25)
            .min(self.area().w() as f32 / 430.)
    }
    pub fn top(&self) -> i32 {
        self.area().t
            + if self.cfg.on("HideBar") {
                0
            } else {
                sc(self.cfg.p("BarHeight"), self.bar_factor())
            }
    }
    pub fn dock_dims(&self) -> (Vec<String>, usize, i32, f32, i32, i32) {
        let p = &self.cfg;
        let w = self.area();
        let k = (self.scale() * p.p("DockSize") as f32 / 100.).min(w.w() as f32 / 755.);
        let pitch = 42 + p.p("Space");
        let mut all = p.pins.clone();
        if p.on("Running") {
            all.extend(
                self.apps
                    .running
                    .iter()
                    .filter(|k| !p.pins.contains(k))
                    .cloned(),
            );
        }
        let extra = if p.on("DockBin") { pitch + 15 } else { 0 } + self.chip_room();
        let cap = (((w.w() as f32 / k) as i32 - 257 - extra) / pitch).max(1) as usize;
        let pages = all.len() > cap;
        let offset = self.offset.min(all.len().saturating_sub(cap));
        let visible = all.len().min(cap);
        let div = offset < p.pins.len() && offset + visible > p.pins.len();
        let width =
            extra + 60 + 15 + (1 + visible as i32) * pitch + 15 * div as i32 + 60 * pages as i32;
        let x = w.l + (w.w() - sc(width, k)) * p.p("DockAlign") / 2;
        let y = w.b - sc(89, k) - sc(p.p("Bottom"), self.dpi);
        (all, cap, width, k, x, y)
    }
    pub fn dock(&mut self) -> Frame {
        let (all, cap, width, k, x, y) = self.dock_dims();
        let p = &self.cfg;
        let t = Palette::new(p);
        let pitch = 42 + p.p("Space");
        let mut f = Frame::new(x, y, width, 89, k);
        let r = 33.min(sc(p.p("Corner"), 1.3));
        if t.shadow {
            f.c.shadow(17, 12, width - 34, 65, r);
        }
        f.c.card(17, 12, width - 34, 65, r, t.bar);
        f.hit(17, 12, width - 34, 65, Menu);
        let mut left = 30;
        f.c.logo(
            left + pitch / 2,
            43,
            sc(43, *self.scales.get("").unwrap_or(&1.)),
            t,
        );
        f.hit(left, 15, pitch, 59, Start);
        f.hint("Пуск");
        left += pitch;
        f.c.card(left + 7, 27, 1, 34, 0, t.dim);
        left += 15;
        if self.docked() && p.p("IslandPosition") == 0 {
            self.draw_chip(&mut f, left, t);
            left += self.chip_room();
        }
        if all.len() > cap {
            f.sym(left, 29, 30, 0, t.text, 0xe76b, 15, DockPage(-(cap as i32)));
            left += 30;
        }
        self.offset = self.offset.min(all.len().saturating_sub(cap));
        for (index, id) in all.iter().enumerate().skip(self.offset).take(cap) {
            if index == p.pins.len() && index > self.offset {
                f.c.card(left + 7, 27, 1, 34, 0, t.dim);
                left += 15;
            }
            let x = left + pitch / 2;
            let dim = sc(42, *self.scales.get(id).unwrap_or(&1.));
            self.apps.bubble(&mut f.c, t, id, x, 43, dim, p.p("Style"));
            f.hit(left, 15, pitch, 59, Dock(id.clone()));
            if let Some(app) = self.apps.entries.get(id) {
                let n = app.windows.len().min(3) as i32;
                f.hint(&app.name);
                if p.on("Badges") {
                    if let Some(n) = crate::suite::badge(&app.windows) {
                        let text = if n > 99 {
                            "99+".to_string()
                        } else {
                            n.to_string()
                        };
                        let bw = if n > 9 { 25 } else { 20 };
                        f.c.card(x + 3, 17, bw, 19, 10, 0xffffb4ac);
                        f.c.text(&text, x + 3, 17, bw, 19, 11, 0xff591816, 1, 1);
                    }
                }
                let active = app.windows.iter().any(|win| win.h == self.apps.fg);
                if n > 0 && p.on("Dots") {
                    let mut dx = x - (n * 7 - 2 + 7 * active as i32) / 2;
                    for j in 0..n {
                        let w = if active && j == 0 { 12 } else { 5 };
                        f.c.card(dx, 69, w, 4, 2, if active { t.ac } else { t.faint });
                        dx += w + 2;
                    }
                }
            }
            if self.insert == Some(index) {
                f.c.card(left, 23, 3, 42, 2, t.ac);
            }
            left += pitch;
        }
        if all.len() > cap {
            f.sym(left, 29, 30, 0, t.text, 0xe76c, 15, DockPage(cap as i32));
            left += 30;
        }
        if self.docked() && p.p("IslandPosition") == 1 {
            self.draw_chip(&mut f, left + 5, t);
            left += self.chip_room();
        }
        if p.on("DockBin") {
            f.c.card(left + 7, 27, 1, 34, 0, t.dim);
            let x = left + 15 + pitch / 2;
            f.sym(
                x - 20,
                23,
                40,
                if self.hover == Bin { t.ac } else { t.mid },
                if self.hover == Bin { t.ink } else { t.ac },
                0xe74d,
                20,
                Bin,
            );
            f.hint("Корзина Windows");
        }
        f
    }
    pub fn start(&mut self) -> Frame {
        let p = &self.cfg;
        let t = Palette::new(p);
        let w = self.area();
        let (_, _, _, _, dx, dy) = self.dock_dims();
        let k = (self.scale() * p.p("StartSize") as f32 / 100.)
            .min(w.w() as f32 / 550.)
            .min((dy - self.top() + 10) as f32 / 578.)
            .max(0.15);
        let x = if p.on("AlignStart") {
            dx.min(w.r - sc(550, k)).max(w.l)
        } else {
            w.l + (w.w() - sc(550, k)) / 2
        };
        let mut f = Frame::new(x, dy - sc(565, k), 550, 578, k);
        if t.shadow {
            f.c.shadow(16, 16, 518, 546, p.p("Corner"));
        }
        f.c.card(16, 16, 518, 546, p.p("Corner"), t.bg);
        f.c.card(38, 36, 474, 52, 26, t.tile);
        f.c.glyph(0xe721, 68, 62, 20, t.ac);
        let q = &self.query;
        f.c.text(
            if q.is_empty() {
                "Поиск приложений"
            } else {
                q
            },
            92,
            36,
            361,
            52,
            16,
            if q.is_empty() { t.faint } else { t.text },
            0,
            0,
        );
        f.sym(466, 44, 36, 0, t.faint, 0xe711, 14, Clear);
        let count = self.matches.len();
        let label = if self.apps.catalog.is_empty() {
            "Загрузка приложений…".into()
        } else if count == 0 {
            "Ничего не найдено".into()
        } else {
            format!(
                "{}   ·   {count}",
                if q.is_empty() {
                    "Все приложения"
                } else {
                    "Найдено"
                }
            )
        };
        f.c.text(&label, 48, 99, 350, 36, 14, t.faint, 1, 0);
        f.sym(468, 99, 36, 0, t.ac, 0xe713, 17, Options);
        let cols = p.p("Columns");
        let pitch = 490 / cols;
        let dim = p.p("AppSize");
        f.scroll = (((count as i32 + cols - 1) / cols) * 98 - 394).max(0);
        self.scroll[START] = self.scroll[START].min(f.scroll);
        f.c.clip(30, 142, 490, 394);
        f.clip = Some(Rect {
            l: 30,
            t: 142,
            r: 520,
            b: 536,
        });
        for (i, id) in self.matches.iter().enumerate() {
            let x = 30 + i as i32 % cols * pitch;
            let y = 142 + (i as i32 / cols) * 98 - self.scroll[START];
            if y >= 536 {
                break;
            }
            if y + 98 <= 142 {
                continue;
            }
            let cy = y + if p.on("Labels") { 36 } else { 48 };
            let a = Launch(id.clone());
            if self.hover == a || i == self.selected {
                f.c.card(x, y, pitch, 98, 24, mix(t.bg, t.ac, 0.21));
            }
            let d = if self.pressed == a {
                sc(dim, 0.94)
            } else if self.hover == a {
                sc(dim, 1.04)
            } else {
                dim
            };
            self.apps
                .bubble(&mut f.c, t, id, x + pitch / 2, cy, d, p.p("Style"));
            let name = &self.apps.entries[id].name;
            if p.on("Labels") {
                f.c.text(name, x + 3, y + 67, pitch - 6, 21, 13, t.text, 0, 1);
            }
            if p.pins.contains(id) {
                let px = x + (pitch + dim) / 2 - 14;
                f.c.card(px, cy + 8, 18, 18, 9, t.ink);
                f.c.glyph(0xe718, px + 9, cy + 17, 10, 0xffffffff);
            }
            f.hit(x, y, pitch, 98, a);
            f.hint(name);
        }
        f
    }
    pub fn bar(&self) -> Frame {
        let p = &self.cfg;
        let t = Palette::new(p);
        let a = self.area();
        let k = self.bar_factor();
        let h = p.p("BarHeight");
        let w = (a.w() as f32 / k).round() as i32;
        let mut f = Frame::new(a.l, a.t, w, h, k);
        f.c.card(0, 0, w, h, 0, t.bar);
        let d = date();
        f.c.logo(24, h / 2, 21, t);
        f.hit(5, 0, 36, h, Start);
        if p.on("IslandApp") && w > 820 {
            let name = self
                .apps
                .running
                .iter()
                .filter_map(|k| self.apps.entries.get(k))
                .find(|e| e.windows.iter().any(|v| v.h == self.apps.fg))
                .map_or("Рабочий стол", |e| e.name.as_str());
            let size = ((w - p.p("IslandW")) / 2 - 60).clamp(100, 205);
            f.c.text(name, 47, 0, size, h, 13, t.text, 1, 0);
            f.hit(42, 0, size + 6, h, ActiveMenu);
            f.hint("Действия с окном");
            if p.on("BarDate") && w > 1270 {
                f.c.text(&d.day(), size + 54, 0, 150, h, 12, t.faint, 0, 0);
                f.hit(size + 52, 0, 150, h, Hub(3));
            }
        } else if p.on("BarDate") && w > 625 {
            f.c.text(&d.day(), 42, 0, 170, h, 13, t.text, 1, 1);
            f.hit(42, 0, 170, h, Uri("dateandtime"));
        }
        let mut x = w - 94;
        f.c.card(x, h / 2 - 13, 86, 27, 14, t.mid);
        f.hit(x, 0, 86, h, Shade);
        if p.on("StatusTime") {
            f.c.text(&d.clock(p.on("Twelve")), x, 0, 65, h, 13, t.text, 1, 1);
        }
        f.c.glyph(0xe70d, x + 70, h / 2, 12, t.ac);
        if p.on("Power") {
            x -= 74;
            f.c.text(&power(), x, 0, 70, h, 12, t.faint, 1, 1);
            f.hit(x, 0, 70, h, Uri("powersleep"));
        }
        if p.on("BarAudio") {
            x -= 31;
            f.sym(
                x,
                h / 2 - 15,
                30,
                0,
                t.text,
                if self.mute { 0xe74f } else { 0xe767 },
                16,
                Uri("sound"),
            );
        }
        if p.on("Network") {
            x -= 31;
            f.sym(
                x,
                h / 2 - 15,
                30,
                0,
                t.text,
                if self.online { 0xe839 } else { 0xe774 },
                16,
                Uri("network-status"),
            );
        }
        if p.on("BarKeys") {
            let lang = unsafe {
                GetKeyboardLayout(GetWindowThreadProcessId(foreground(), std::ptr::null_mut()))
            } & 0xffff;
            x -= 40;
            f.c.text(
                match lang & 1023 {
                    25 => "РУС",
                    9 => "ENG",
                    34 => "УКР",
                    7 => "DEU",
                    12 => "FRA",
                    _ => "⌨",
                },
                x,
                0,
                38,
                h,
                12,
                t.faint,
                1,
                1,
            );
            f.hit(x, 0, 38, h, Uri("typing"));
        }
        f
    }
    pub fn clock(&self) -> Frame {
        let p = &self.cfg;
        let w = self.area();
        let t = Palette::new(p);
        let dark = p.on("ClockDark");
        let h = if p.on("Date") { 324 } else { 266 };
        let room = w.b - self.top();
        let factor = (w.w() as f32 / 1420.).min(room as f32 / 840.);
        let k = (factor * p.p("Scale") as f32 / 110.).clamp(0.55, 1.15) * p.p("ClockSize") as f32
            / 100.
            * self.dpi;
        let k = k.min(w.w() as f32 / 348.).min(room as f32 / h as f32);
        let x = w.l + (w.w() - sc(348, k)) * p.p("ClockX") / 100;
        let y = self.top() + (room - sc(h, k)) * p.p("ClockY") / 100;
        let mut f = Frame::new(x, y, 348, h, k);
        let d = date();
        let points = (0..360)
            .map(|i| {
                let a = (i as f32).to_radians();
                let r = 115.
                    + if p.p("ClockStyle") == 1 {
                        0.
                    } else {
                        6. * (12. * a).cos()
                    };
                [174. + r * a.cos(), 135. + r * a.sin()]
            })
            .collect::<Vec<_>>();
        let pale = mix(t.ac, 0xffffff, 0.66);
        let fg = if dark { pale } else { t.ink };
        f.c.poly(&points, if dark { t.ink } else { pale });
        let pt = |v: f32, r: f32| {
            let u = v * std::f32::consts::TAU;
            (174. + r * u.sin(), 135. - r * u.cos())
        };
        let tm = d.clock(p.on("Twelve"));
        if p.p("ClockStyle") == 2 {
            f.c.text(
                &tm,
                61,
                85,
                226,
                100,
                if p.on("Twelve") { 32 } else { 43 },
                fg,
                1,
                1,
            );
        } else {
            if p.p("ClockStyle") == 1 {
                for j in 0..12 {
                    let (x, y) = pt(j as f32 / 12., 99.);
                    f.c.circle(x, y, if j % 3 == 0 { 4. } else { 2. }, t.ac);
                }
            }
            let (x, y) = pt((d.hour % 12) as f32 / 12. + d.min as f32 / 720., 59.);
            f.c.line(174., 135., x, y, 18., fg);
            let (x, y) = pt(d.min as f32 / 60., 86.);
            f.c.line(
                174.,
                135.,
                x,
                y,
                12.,
                if dark { t.ac } else { mix(t.ac, t.ink, 0.65) },
            );
        }
        if p.on("Seconds") {
            let (x, y) = pt(d.sec as f32 / 60., 95.);
            f.c.circle(x, y, 7., if dark { 0xffe6d9ff } else { 0xffff8552 });
        }
        if p.on("Date") {
            let v = if p.p("ClockStyle") == 2 {
                d.day()
            } else {
                format!("{}   ·   {}", tm, d.day())
            };
            let len = (v.chars().count() as i32 * 8 + 43).min(336);
            f.c.card(174 - len / 2, 270, len, 42, 21, t.bar);
            f.c.text(&v, 174 - len / 2, 270, len, 42, 15, t.text, 1, 1);
        }
        f
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn animation_reversal() {
        let mut a = Tween::default();
        a.set(true, 0, 245);
        let m = a.sample(68);
        a.set(false, 68, 245);
        assert_eq!(a.sample(68), m);
        assert_eq!(a.sample(500), (0., 0.));
        a.set(true, 600, 0);
        assert_eq!(a.sample(600), (1., 1.));
    }
}
