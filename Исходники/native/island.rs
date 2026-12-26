//! Local activities. Timers use monotonic deadlines, dates use local calendar days.
use crate::{
    app::App,
    config::{write, Config},
    paint::*,
    platform::*,
    services::Request,
    update::profile,
    view::*,
};
use std::path::PathBuf;
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Tab(usize),
    Page(i32),
    Timer,
    Reset,
    Status(usize),
    Edit(usize),
    New,
    Commit,
    Delete(usize),
    Date(i32),
    Month(i32),
    Today,
    Due,
    Options,
}
fn action(a: Action) -> Act {
    Act::IslandAction(a)
}
#[derive(Clone, PartialEq, Debug)]
struct Task {
    state: usize,
    due: i32,
    body: String,
}
const MONTHS: [&str; 12] = [
    "Январь",
    "Февраль",
    "Март",
    "Апрель",
    "Май",
    "Июнь",
    "Июль",
    "Август",
    "Сентябрь",
    "Октябрь",
    "Ноябрь",
    "Декабрь",
];
fn today() -> i32 {
    let d = date();
    d.year as i32 * 10000 + d.month as i32 * 100 + d.day as i32
}
fn days(y: i32, m: i32) -> i32 {
    match m {
        2 => 28 + (y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)) as i32,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
fn valid(n: i32) -> bool {
    let (y, m, d) = (n / 10000, n / 100 % 100, n % 100);
    (1601..=9999).contains(&y) && (1..=12).contains(&m) && (1..=days(y, m)).contains(&d)
}
fn offset(y: i32, m: i32) -> i32 {
    let yy = y - (m < 3) as i32;
    (yy + yy / 4 - yy / 100 + yy / 400 + [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4][m as usize - 1]) % 7
}
fn shift(n: i32, by: i32) -> i32 {
    let total = (n / 10000 * 12 + n / 100 % 100 - 1 + by).clamp(1601 * 12, 9999 * 12 + 11);
    let (y, m) = (total / 12, total % 12 + 1);
    y * 10000 + m * 100 + (n % 100).min(days(y, m))
}
fn due_tag(s: &str, default: i32, now: i32) -> (&str, i32) {
    let Some((text, token)) = s.rsplit_once(" @") else {
        return (s, default);
    };
    if text.trim().is_empty() {
        return (s, default);
    }
    let due = match &*token.to_lowercase() {
        "сегодня" | "today" => now,
        "завтра" | "tomorrow" => {
            if now % 100 < days(now / 10000, now / 100 % 100) {
                now + 1
            } else {
                shift(now / 100 * 100 + 1, 1)
            }
        }
        "нет" | "none" => 0,
        _ => {
            let v: Vec<_> = token.split(['.', '/']).collect();
            if !(2..=3).contains(&v.len()) {
                return (s, default);
            }
            let (Ok(d), Ok(m)) = (v[0].parse::<i32>(), v[1].parse::<i32>()) else {
                return (s, default);
            };
            let y = v
                .get(2)
                .map_or(now / 10000, |v| v.parse::<i32>().unwrap_or_default());
            if !(1601..=9999).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
                return (s, default);
            }
            let n = y * 10000 + m * 100 + d;
            let n = if v.len() == 2 && n < now {
                n + 10000
            } else {
                n
            };
            if !valid(n) {
                return (s, default);
            }
            n
        }
    };
    (text.trim_end(), due)
}
fn short(n: i32) -> String {
    if n == 0 {
        "Без даты".into()
    } else if n == today() {
        "Сегодня".into()
    } else {
        format!("{:02}.{:02}", n % 100, n / 100 % 100)
    }
}
fn parse(raw: &str) -> Vec<Task> {
    raw.lines()
        .filter_map(|line| {
            let mut v = line.splitn(3, '\t');
            let state = v.next()?.parse().ok()?;
            let due = v.next()?.parse().ok()?;
            let body = v.next()?.trim();
            if state > 3 || body.is_empty() || due != 0 && !valid(due) {
                return None;
            }
            Some(Task {
                state,
                due,
                body: body.into(),
            })
        })
        .collect()
}
fn pack(v: &[Task]) -> String {
    v.iter()
        .map(|t| format!("{}\t{}\t{}\n", t.state, t.due, t.body))
        .collect()
}
#[repr(C)]
#[derive(Default)]
struct Memory {
    size: u32,
    load: u32,
    bytes: [u64; 7],
}
#[link(name = "kernel32")]
extern "system" {
    fn GetSystemTimes(idle: &mut u64, k: &mut u64, u: &mut u64) -> i32;
    fn GlobalMemoryStatusEx(p: &mut Memory) -> i32;
}
#[derive(Clone, Copy)]
pub struct FileActivity {
    pub h: H,
    pub pid: u32,
    pub kind: usize,
    pub pct: i32,
    pub last: i64,
}
impl FileActivity {
    fn title(self) -> &'static str {
        match self.kind {
            1 => "Копирование",
            2 => "Перенос",
            _ => "В корзину",
        }
    }
}
pub struct State {
    pub transfer: Option<FileActivity>,
    pub places: Vec<(String, PathBuf)>,
    pub favs: Vec<PathBuf>,
    pub tab: usize,
    pub wait: i64,
    pub peek: bool,
    pub away: i64,
    pub draft: String,
    pub typing: bool,
    tasks: Vec<Task>,
    editing: Option<usize>,
    ask: Option<usize>,
    due: i32,
    day: i32,
    view_day: bool,
    pub page: usize,
    pub target: Option<(H, u32)>,
    end: i64,
    left: i64,
    rest: bool,
    round: usize,
    cpu: i32,
    mem: i32,
    last: (u64, u64),
    last_media: i64,
}
impl State {
    pub fn load(p: &Config) -> Self {
        let tasks = std::fs::read_to_string(profile().join("Pixel.tasks"))
            .map(|s| parse(&s))
            .unwrap_or_default();
        Self {
            transfer: None,
            places: pixel_files::places(),
            favs: pixel_files::favorites(),
            tasks,
            editing: None,
            ask: None,
            tab: p.p("IslandStart") as usize,
            due: 0,
            day: today(),
            view_day: false,
            page: 0,
            target: None,
            peek: false,
            away: 0,
            wait: 0,
            draft: String::new(),
            typing: false,
            end: 0,
            left: 0,
            rest: false,
            round: 0,
            cpu: -1,
            mem: -1,
            last: (0, 0),
            last_media: 0,
        }
    }
    fn sample(&mut self) {
        unsafe {
            let (mut idle, mut k, mut u) = (0, 0, 0);
            if GetSystemTimes(&mut idle, &mut k, &mut u) != 0 {
                let total = k + u;
                let span = total.saturating_sub(self.last.0);
                if self.last.0 > 0 && span > 0 {
                    self.cpu = (100
                        - idle.saturating_sub(self.last.1) * 100
                            / span.max(1).max(idle.saturating_sub(self.last.1)))
                        as i32;
                }
                self.last = (total, idle);
            }
            let mut m = Memory {
                size: 64,
                ..Default::default()
            };
            if GlobalMemoryStatusEx(&mut m) != 0 {
                self.mem = m.load as i32;
            }
        }
    }
    fn duration(&self, p: &Config) -> i64 {
        60000
            * p.p(if !self.rest {
                "FocusTime"
            } else if self.round % 4 == 0 {
                "RestTime"
            } else {
                "BreakTime"
            }) as i64
    }
    fn remain(&self, p: &Config) -> i64 {
        if self.end > 0 {
            (self.end - time()).max(0)
        } else if self.left > 0 {
            self.left
        } else {
            self.duration(p)
        }
    }
    fn stamp(&self, p: &Config) -> String {
        let s = (self.remain(p) + 999) / 1000;
        format!("{:02}:{:02}", s / 60, s % 60)
    }
    fn pending(&self) -> usize {
        self.tasks.iter().filter(|t| t.state != 3).count()
    }
    fn next(&self) -> Option<&Task> {
        self.tasks.iter().filter(|t| t.state != 3).min_by_key(|t| {
            if t.due == 0 {
                i32::MAX
            } else {
                t.due
            }
        })
    }
    fn items(&self) -> Vec<usize> {
        self.tasks
            .iter()
            .enumerate()
            .filter(|(_, t)| !self.view_day || t.due == self.day)
            .map(|(i, _)| i)
            .collect()
    }
    fn paths(&self) -> Vec<(String, PathBuf)> {
        let mut v = self.places.clone();
        for p in &self.favs {
            if !v.iter().any(|(_, path)| path == p) {
                v.push((
                    p.file_name()
                        .unwrap_or(p.as_os_str())
                        .to_string_lossy()
                        .into(),
                    p.clone(),
                ));
            }
        }
        v
    }
}
impl App {
    pub fn hub_second(&mut self, now: i64) {
        let h = &mut self.ui.hub;
        if h.transfer.is_some_and(|f| {
            now - f.last > 2100 || pid(f.h) != f.pid || !self.ui.cfg.on("IslandFiles")
        }) {
            h.transfer = None;
            self.dirty[DOCK] = true;
        }
        if h.end > 0 && now >= h.end {
            h.end = 0;
            h.left = 0;
            h.rest = !h.rest;
            if h.rest {
                h.round += 1;
            }
            let msg = if h.rest {
                "Время отдохнуть"
            } else {
                "Перерыв закончен"
            };
            if !self.fullscreen {
                self.toast(msg);
            }
        }
        if self.fullscreen {
            return;
        }
        if self.ui.cfg.on("IslandStats") && (self.show[HUB] || self.show[BOARD]) {
            self.ui.hub.sample();
        }
        if (self.show[CAP] || self.show[HUB] || self.ui.docked() && self.show[DOCK])
            && !self.show[SHADE]
            && self.ui.cfg.on("IslandMedia")
            && now - self.ui.hub.last_media > 2400
        {
            self.ui.hub.last_media = now;
            let _ = self.send.send(Request::Player(0));
        }
        self.dirty[CAP] = true;
        self.dirty[BOARD] = true;
        self.dirty[HUB] = true;
    }
    pub fn hub_tick(&mut self, i: usize, p: Pt, now: i64) {
        let on = self.ui.cfg.on("Island") && !self.fullscreen;
        let (x, y, w, k) = self.ui.cap_bounds();
        let zone = p.x >= x && p.x < x + sc(w, k) && p.y >= y && p.y < y + sc(6, k).max(3);
        let active =
            on && !self.show[SHADE] && !self.show[START] && !self.show[MENU] && !self.show[CHOICE];
        let show = active
            && (self.show[BAR]
                || !self.sleeping
                || !self.ui.cfg.on("IslandHide")
                || zone
                || i == CAP
                || self.show[HUB]);
        let docked = self.ui.docked();
        self.set(CAP, show && !docked);
        self.set(
            BOARD,
            self.ui.cfg.on("Board")
                && !self.fullscreen
                && (!self.sleeping || self.drag.as_ref().is_some_and(|p| p.panel == BOARD)),
        );
        if self.fullscreen {
            self.set(HUB, false);
            return;
        }
        let hovered = active
            && if docked {
                i == DOCK && self.ui.hover == Act::Hub(4)
            } else {
                i == CAP || zone
            };
        if !hovered {
            self.ui.hub.wait = 0;
        }
        if hovered
            && self.drag.is_none()
            && !key(1)
            && !key(27)
            && !self.show[HUB]
            && self.ui.cfg.on("IslandAuto")
        {
            if self.ui.hub.wait == 0 {
                self.ui.hub.wait = now;
            }
            if self.ui.hub.wait > 0 && now - self.ui.hub.wait >= self.ui.cfg.p("IslandDelay") as i64
            {
                self.ui.hub.tab = self.ui.cfg.p("IslandStart") as usize;
                self.ui.hub.page = 0;
                self.ui.hub.target = None;
                self.ui.hub.wait = -1;
                self.open(HUB, false);
            }
        }
        if self.show[HUB] {
            if i == HUB || hovered || self.drag.is_some() {
                self.ui.hub.away = 0;
            } else if self.ui.hub.away == 0 {
                self.ui.hub.away = now;
            }
            if self.ui.hub.peek
                && self.ui.hub.away > 0
                && now - self.ui.hub.away >= self.ui.cfg.p("IslandLeave") as i64
            {
                self.set(HUB, false);
            }
        }
    }
    pub fn island_action(&mut self, a: Action) {
        use Action::*;
        let h = &mut self.ui.hub;
        let undo = h.tasks.clone();
        if !matches!(a, Delete(_)) {
            h.ask = None;
        }
        match a {
            Tab(i) => {
                h.tab = i;
                h.page = 0;
                h.target = None;
                if i == 2 {
                    h.view_day = false;
                }
            }
            Page(d) => {
                let last = match h.tab {
                    4 => {
                        self.ui
                            .apps
                            .running
                            .iter()
                            .map(|id| self.ui.apps.entries[id].windows.len())
                            .sum::<usize>()
                            .saturating_sub(1)
                            / 4
                    }
                    1 => h.paths().len().saturating_sub(1) / 6,
                    2 => h.items().len().saturating_sub(1) / 4,
                    _ => 0,
                };
                h.page = (h.page as i32 + d).clamp(0, last as i32) as usize;
            }
            Timer => {
                if h.end > 0 {
                    h.left = h.remain(&self.ui.cfg).max(1);
                    h.end = 0;
                } else {
                    h.end = time() + h.remain(&self.ui.cfg);
                }
            }
            Reset => {
                h.left = 0;
                h.end = 0;
                h.rest = false;
                h.round = 0;
            }
            Status(i) => {
                if let Some(t) = h.tasks.get_mut(i) {
                    t.state = (t.state + 1) % 4;
                }
            }
            Edit(i) => {
                if let Some(t) = h.tasks.get(i) {
                    h.draft = t.body.clone();
                    h.editing = Some(i);
                    h.due = t.due;
                    h.typing = true;
                }
            }
            New => {
                if !h.typing {
                    h.due = if h.view_day { h.day } else { 0 };
                }
                h.typing = true;
            }
            Commit => {
                let (raw, due) = due_tag(h.draft.trim(), h.due, today());
                let body = raw.to_string();
                h.due = due;
                if h.view_day && h.due != h.day {
                    h.view_day = false;
                }
                if !body.is_empty() {
                    if let Some(i) = h.editing.take() {
                        if let Some(t) = h.tasks.get_mut(i) {
                            t.body = body;
                            t.due = h.due;
                        }
                    } else {
                        h.tasks.insert(
                            0,
                            Task {
                                state: 0,
                                due: h.due,
                                body,
                            },
                        );
                    }
                    h.page = 0;
                    h.draft.clear();
                    h.due = 0;
                    h.typing = false;
                } else {
                    h.typing = true;
                }
            }
            Delete(i) => {
                if h.ask == Some(i) && i < h.tasks.len() {
                    h.tasks.remove(i);
                    h.ask = None;
                    h.editing = None;
                    h.draft.clear();
                    h.typing = false;
                } else {
                    h.ask = Some(i);
                }
            }
            Date(n) => {
                h.day = n;
                h.tab = 2;
                h.view_day = true;
                h.page = 0;
                h.due = n;
                h.typing = true;
            }
            Month(n) => h.day = shift(h.day, n),
            Today => h.day = today(),
            Due => {
                if h.due == 0 {
                    h.due = today();
                    h.typing = true;
                } else {
                    h.due = 0;
                    h.view_day = false;
                }
            }
            Options => {
                self.open(OPTIONS, true);
                self.act(OPTIONS, Act::Section(8), 0, cursor());
                return;
            }
        }
        if undo != h.tasks
            && !self.qa
            && write(&profile().join("Pixel.tasks"), pack(&h.tasks).as_bytes()).is_err()
        {
            h.tasks = undo;
            self.toast("Не удалось записать задачу");
        }
        self.dirty[HUB] = true;
        self.dirty[CAP] = true;
        self.dirty[BOARD] = true;
    }
}

pub(crate) fn pager(f: &mut Frame, t: Palette, caption: &str, n: usize, total: usize) {
    f.c.text(caption, 34, 128, 300, 32, 15, t.text, 1, 0);
    if total > 1 {
        f.c.text(
            &format!("{} / {total}", n + 1),
            350,
            128,
            50,
            32,
            13,
            t.faint,
            1,
            1,
        );
        if n > 0 {
            f.sym(
                409,
                128,
                32,
                t.mid,
                t.text,
                0xe76b,
                13,
                action(Action::Page(-1)),
            );
        }
        if n + 1 < total {
            f.sym(
                448,
                128,
                32,
                t.mid,
                t.text,
                0xe76c,
                13,
                action(Action::Page(1)),
            );
        }
    }
}
fn pct(n: i32) -> String {
    if n < 0 {
        "…".into()
    } else {
        format!("{n} %")
    }
}
impl Ui {
    pub fn docked(&self) -> bool {
        self.cfg.on("Island") && self.cfg.p("IslandPosition") != 2
    }
    pub fn chip_room(&self) -> i32 {
        if self.docked() {
            self.cfg.p("ChipWidth") + 14
        } else {
            0
        }
    }
    pub fn draw_chip(&self, f: &mut Frame, x: i32, t: Palette) {
        let w = self.cfg.p("ChipWidth");
        let hot = self.hover == Act::Hub(4);
        let bg = if hot { mix(t.tile, t.ac, 0.23) } else { t.tile };
        let media = self
            .media
            .as_ref()
            .filter(|m| m.playing && self.cfg.on("IslandMedia"));
        let (glyph, label) = if let Some(op) = self.hub.transfer {
            (0xe8b7, op.title().into())
        } else if let Some(m) = media {
            (0xe8d6, m.title.clone())
        } else if self.hub.end > 0 {
            (
                0xe916,
                if self.hub.rest {
                    "Перерыв"
                } else {
                    "Фокус"
                }
                .into(),
            )
        } else if let Some(v) = self.hub.next() {
            (0xe9d5, v.body.clone())
        } else {
            (0xe8bd, "Обзор".into())
        };
        let right = if let Some(op) = self.hub.transfer {
            format!("{} %", op.pct)
        } else if self.hub.end > 0 {
            self.hub.stamp(&self.cfg)
        } else {
            date().clock(self.cfg.on("Twelve"))
        };
        f.c.card(x, 22, w, 43, 22, bg);
        f.c.card(x + 5, 27, 33, 33, 17, t.ac);
        f.c.glyph(glyph, x + 21, 43, 17, t.ink);
        if w >= 146 {
            f.c.text(&label, x + 46, 22, w - 105, 43, 13, t.text, 1, 0);
        }
        f.c.text(&right, x + w - 60, 22, 49, 43, 13, t.ac, 1, 2);
        f.hit(x, 17, w, 54, Act::Hub(4));
    }
    fn cap_bounds(&self) -> (i32, i32, i32, f32) {
        let a = self.area();
        let k = self.bar_factor();
        let mut w = self.cfg.p("IslandW");
        let space = (a.w() as f32 / k) as i32;
        if !self.cfg.on("HideBar") {
            w = w.min((space - 580).max(135));
        }
        let x = a.l + sc(space - w, self.cfg.p("IslandX") as f32 * k / 100.);
        let x = if !self.cfg.on("HideBar") && space >= w + 560 {
            x.clamp(
                a.l + sc(260, k),
                (a.r - sc(w + 292, k)).max(a.l + sc(260, k)),
            )
        } else {
            x
        };
        (x, a.t, w, k)
    }
    pub fn capsule(&self) -> Frame {
        let (x, y, w, k) = self.cap_bounds();
        let t = Palette::new(&self.cfg);
        let h = if self.cfg.on("HideBar") {
            34
        } else {
            self.cfg.p("BarHeight")
        };
        let mut f = Frame::new(x, y, w, h, k);
        let bg = if self.hover == Act::Hub(4) {
            mix(t.tile, t.ac, 0.22)
        } else {
            mix(t.tile, 0xff080f17, 0.25)
        };
        f.c.sheet(
            0,
            0,
            w,
            h,
            if self.cfg.on("HideBar") { 2 } else { h / 2 },
            h / 2,
            bg,
            bg,
        );
        let active = self
            .media
            .as_ref()
            .filter(|m| m.playing && self.cfg.on("IslandMedia"));
        let right = if let Some(op) = self.hub.transfer {
            format!("{} %", op.pct)
        } else if self.hub.end > 0 {
            self.hub.stamp(&self.cfg)
        } else {
            date().clock(self.cfg.on("Twelve"))
        };
        let (icon, label) = if let Some(op) = self.hub.transfer {
            (0xe8b7, op.title().into())
        } else if let Some(m) = active {
            (0xe8d6, m.title.clone())
        } else if self.hub.end > 0 {
            (
                0xe916,
                if self.hub.rest {
                    "Перерыв"
                } else {
                    "Фокус"
                }
                .into(),
            )
        } else if let Some(task) = self.hub.next() {
            (0xe9d5, task.body.clone())
        } else {
            (0xe8b7, "Pixel Files".into())
        };
        f.c.glyph(icon, 19, h / 2, 16, t.ac);
        f.c.text(&label, 34, 0, w - 99, h, 13, t.text, 1, 0);
        f.c.text(&right, w - 65, 0, 53, h, 13, t.ac, 1, 2);
        f.hit(0, 0, w, h, Act::Hub(4));
        f
    }
    pub fn hub_frame(&self) -> Frame {
        use Action::*;
        let h = &self.hub;
        let t = Palette::new(&self.cfg);
        let a = self.area();
        let (cx, cy, cw, kc) = self.cap_bounds();
        let y =
            cy + sc(
                if self.cfg.on("HideBar") {
                    32
                } else {
                    self.cfg.p("BarHeight")
                },
                kc,
            ) - 3;
        let k = (self.zoom() * self.cfg.p("IslandScale") as f32 / 100.)
            .min(a.w() as f32 / 512.)
            .min((a.b - y) as f32 / 464.)
            .max(0.15);
        let (cx, cw, kc, k, y) = if self.docked() {
            let (_, _, width, dk, dx, dy) = self.dock_dims();
            let chip = self.cfg.p("ChipWidth");
            let left = if self.cfg.p("IslandPosition") == 0 {
                45 + 42 + self.cfg.p("Space")
            } else {
                width - 30 - self.chip_room() + 5
                    - if self.cfg.on("DockBin") {
                        57 + self.cfg.p("Space")
                    } else {
                        0
                    }
            };
            let k = k.min(((dy - self.top() + 15) as f32 / 464.).max(0.15));
            (dx + sc(left, dk), chip, dk, k, dy + sc(13, dk) - sc(464, k))
        } else {
            (cx, cw, kc, k, y)
        };
        let x = (cx + sc(cw, kc) / 2 - sc(256, k)).clamp(a.l, (a.r - sc(512, k)).max(a.l));
        let mut f = Frame::new(x, y, 512, 464, k);
        let r = self.cfg.p("Corner").clamp(12, 36);
        if t.shadow {
            f.c.shadow(10, 9, 492, 441, r);
        }
        f.c.card(10, 9, 492, 441, r, t.bg);
        f.c.logo(43, 43, 25, t);
        f.c.text(&date().day(), 67, 22, 250, 42, 17, t.text, 1, 0);
        f.sym(359, 25, 36, t.mid, t.ac, 0xe8b7, 17, Act::Files(0));
        f.hint("Открыть Pixel Files");
        f.sym(403, 25, 36, t.mid, t.ac, 0xe713, 17, action(Options));
        f.hint("Настроить островок");
        f.sym(447, 25, 36, t.mid, t.text, 0xe711, 14, Act::Close);
        f.c.card(26, 74, 460, 42, 21, t.tile);
        for (i, label) in ["Обзор", "Файлы", "Задачи", "Календарь", "Окна"]
            .iter()
            .enumerate()
        {
            let sel = h.tab == i;
            let a = action(Tab(i));
            f.btn(
                29 + i as i32 * 91,
                77,
                90,
                36,
                18,
                if sel {
                    t.ac
                } else if self.hover == a {
                    t.mid
                } else {
                    t.tile
                },
                if sel { t.ink } else { t.text },
                label,
                14,
                a,
            );
        }
        match h.tab {
            0 => {
                let player = self.media.as_ref().filter(|_| self.cfg.on("IslandMedia"));
                let (bg, fg) = if player.is_some() && self.hub.transfer.is_none() {
                    (self.artcolor, 0xff251b1c)
                } else {
                    (t.mid, t.text)
                };
                f.c.card(26, 130, 460, 98, 24, bg);
                if let Some(job) = self.hub.transfer {
                    f.c.card(43, 148, 62, 62, 20, t.ac);
                    f.c.glyph(0xe8b7, 74, 179, 29, t.ink);
                    f.c.text(
                        &format!("{}   {} %", job.title(), job.pct),
                        119,
                        149,
                        307,
                        34,
                        18,
                        t.text,
                        1,
                        0,
                    );
                    f.c.card(119, 191, 278, 6, 3, t.tile);
                    if job.pct > 0 {
                        f.c.card(119, 191, (job.pct * 278 / 100).max(4), 6, 3, t.ac);
                    }
                    f.c.glyph(0xe8a7, 449, 177, 21, t.ac);
                    f.hit(26, 130, 460, 98, Act::Win(job.h, job.pid, 4));
                    f.hint("Перейти к операции в Pixel Files");
                } else if let Some(m) = player {
                    if let Some(image) = &self.art {
                        f.c.image(image, 43, 148, 62, 62);
                    } else {
                        f.c.glyph(0xe8d6, 74, 179, 34, fg);
                    }
                    f.c.text(&m.title, 118, 145, 220, 28, 16, fg, 1, 0);
                    f.c.text(&m.artist, 118, 173, 220, 23, 13, fg, 0, 0);
                    if m.end > 0 {
                        let pos =
                            (m.pos + if m.playing { time() - m.stamp } else { 0 }).clamp(0, m.end);
                        f.c.card(119, 204, 204, 4, 2, mix(bg, fg, 0.22));
                        f.c.card(119, 204, sc(204, pos as f32 / m.end as f32), 4, 2, fg);
                    }
                    for (j, g) in [0xe892, if m.playing { 0xe769 } else { 0xe768 }, 0xe893]
                        .into_iter()
                        .enumerate()
                    {
                        f.sym(
                            345 + 43 * j as i32,
                            159,
                            40,
                            if j == 1 { fg } else { bg },
                            if j == 1 { bg } else { fg },
                            g,
                            17,
                            Act::Play(j as i32 + 1),
                        );
                    }
                } else {
                    f.c.card(43, 148, 62, 62, 20, t.ac);
                    f.c.glyph(0xe8b7, 74, 179, 29, t.ink);
                    f.c.text("Pixel Files", 119, 149, 231, 31, 20, t.text, 1, 0);
                    f.c.text(
                        "Папки, диски и избранное",
                        119,
                        179,
                        238,
                        23,
                        14,
                        t.faint,
                        0,
                        0,
                    );
                    f.sym(417, 154, 50, t.ac, t.ink, 0xe8a7, 20, Act::Files(0));
                    f.hit(26, 130, 383, 98, Act::Files(0));
                }
                f.c.card(26, 239, 225, 122, 24, t.mid);
                f.c.text(
                    if h.rest {
                        "Перерыв"
                    } else {
                        "Фокус"
                    },
                    44,
                    251,
                    151,
                    27,
                    15,
                    t.ac,
                    1,
                    0,
                );
                f.c.text(&h.stamp(&self.cfg), 42, 279, 130, 48, 32, t.text, 1, 0);
                f.sym(
                    181,
                    278,
                    49,
                    t.ac,
                    t.ink,
                    if h.end > 0 { 0xe769 } else { 0xe768 },
                    20,
                    action(Timer),
                );
                f.sym(193, 243, 29, 0, t.faint, 0xe72c, 14, action(Reset));
                f.hint("Сбросить таймер");
                f.c.card(44, 337, 182, 6, 3, t.dim);
                f.c.card(
                    44,
                    337,
                    sc(
                        182,
                        (1. - h.remain(&self.cfg) as f32 / h.duration(&self.cfg) as f32)
                            .clamp(0., 1.),
                    ),
                    6,
                    3,
                    t.ac,
                );
                f.c.card(261, 239, 225, 122, 24, t.mid);
                f.c.text("Задачи", 279, 251, 109, 27, 15, t.ac, 1, 0);
                f.c.text(
                    &h.pending().to_string(),
                    278,
                    280,
                    137,
                    42,
                    32,
                    t.text,
                    1,
                    0,
                );
                f.c.text(
                    h.next().map_or("Добавить задачу", |t| t.body.as_str()),
                    279,
                    322,
                    186,
                    24,
                    13,
                    t.faint,
                    0,
                    0,
                );
                f.c.glyph(0xe710, 451, 271, 17, t.ac);
                f.hit(261, 239, 225, 122, action(Tab(2)));
                if self.cfg.on("IslandStats") {
                    for (i, (n, label, g)) in
                        [(h.cpu, "Процессор", 0xe950), (h.mem, "Память", 0xe964)]
                            .into_iter()
                            .enumerate()
                    {
                        let x = 26 + 235 * i as i32;
                        f.c.card(x, 373, 225, 57, 21, t.tile);
                        f.c.glyph(g, x + 25, 401, 18, t.ac);
                        f.c.text(label, x + 46, 373, 107, 57, 14, t.text, 1, 0);
                        f.c.text(&pct(n), x + 147, 373, 60, 57, 14, t.ac, 1, 2);
                    }
                } else {
                    f.btn(
                        26,
                        373,
                        225,
                        57,
                        21,
                        t.mid,
                        t.text,
                        "Приложения",
                        15,
                        Act::Start,
                    );
                    f.btn(
                        261,
                        373,
                        225,
                        57,
                        21,
                        t.mid,
                        t.text,
                        "Шторка",
                        15,
                        Act::Shade,
                    );
                }
            }
            1 => {
                let entries = h.paths();
                let pages = entries.len().div_ceil(6).max(1);
                let n = h.page.min(pages - 1);
                pager(&mut f, t, "Быстрый доступ", n, pages);
                for (i, (name, path)) in entries.iter().skip(n * 6).take(6).enumerate() {
                    let x = 26 + (i % 2) as i32 * 235;
                    let y = 171 + (i / 2) as i32 * 67;
                    let a = Act::OpenPath(path.clone());
                    f.c.card(
                        x,
                        y,
                        225,
                        60,
                        20,
                        if self.hover == a { t.chip } else { t.mid },
                    );
                    let glyph = [0xe770, 0xe896, 0xe8a5, 0xe91b, 0xe8d6, 0xe714][i];
                    f.c.glyph(
                        if n == 0 { glyph } else { 0xe735 },
                        x + 29,
                        y + 30,
                        21,
                        t.ac,
                    );
                    f.c.text(name, x + 53, y, 159, 60, 15, t.text, 1, 0);
                    f.hit(x, y, 225, 60, a);
                    f.hint(&path.to_string_lossy());
                }
                f.btn(
                    26,
                    382,
                    225,
                    48,
                    24,
                    t.ac,
                    t.ink,
                    "Открыть Pixel Files",
                    14,
                    Act::Files(0),
                );
                f.btn(
                    261,
                    382,
                    225,
                    48,
                    24,
                    t.mid,
                    t.text,
                    "Новое окно",
                    14,
                    Act::Files(1),
                );
            }
            2 => {
                let list = h.items();
                let pages = list.len().div_ceil(4).max(1);
                let n = h.page.min(pages - 1);
                let label = if h.view_day {
                    format!("Задачи  ·  {}   /   Все", short(h.day))
                } else {
                    format!("Осталось задач   {}", h.pending())
                };
                pager(&mut f, t, &label, n, pages);
                f.hit(32, 128, 260, 32, action(Tab(2)));
                if list.is_empty() {
                    f.c.card(219, 188, 74, 74, 26, t.mid);
                    f.c.glyph(0xe9d5, 256, 225, 32, t.ac);
                    f.c.text("Планов пока нет", 40, 268, 432, 32, 18, t.text, 1, 1);
                    f.c.text(
                        "Запишите задачу ниже или выберите дату",
                        36,
                        300,
                        440,
                        30,
                        14,
                        t.faint,
                        0,
                        1,
                    );
                }
                for (line, &i) in list.iter().skip(n * 4).take(4).enumerate() {
                    let v = &h.tasks[i];
                    let y = 166 + line as i32 * 49;
                    let ask = h.ask == Some(i);
                    f.c.card(26, y, 460, 45, 17, t.mid);
                    let color = if v.state == 3 { 0xffade9c8 } else { t.ac };
                    f.btn(
                        33,
                        y + 6,
                        100,
                        33,
                        16,
                        color,
                        t.ink,
                        ["План", "В работе", "Ожидание", "Готово"][v.state],
                        12,
                        action(Status(i)),
                    );
                    f.c.text(
                        if ask {
                            "Удалить? Нажмите ещё раз"
                        } else {
                            &v.body
                        },
                        144,
                        y,
                        if ask { 290 } else { 212 },
                        45,
                        14,
                        t.text,
                        1,
                        0,
                    );
                    f.hit(140, y, 218, 45, action(Edit(i)));
                    if v.due != 0 && !ask {
                        f.c.text(&short(v.due), 358, y, 81, 45, 12, t.ac, 1, 1);
                    }
                    f.sym(
                        443,
                        y + 6,
                        33,
                        if ask { 0xffffb4ac } else { t.tile },
                        if ask { 0xff431513 } else { t.faint },
                        0xe74d,
                        14,
                        action(Delete(i)),
                    );
                }
                f.c.card(26, 374, 460, 55, 25, t.tile);
                let entry = if h.typing {
                    format!(
                        "{}│",
                        h.draft
                            .chars()
                            .rev()
                            .take(31)
                            .collect::<Vec<_>>()
                            .into_iter()
                            .rev()
                            .collect::<String>()
                    )
                } else {
                    "Новая задача   @завтра".into()
                };
                f.c.text(
                    &entry,
                    44,
                    374,
                    272,
                    55,
                    14,
                    if h.typing { t.text } else { t.faint },
                    0,
                    0,
                );
                f.hit(26, 374, 292, 55, action(New));
                f.btn(
                    321,
                    383,
                    106,
                    37,
                    19,
                    t.mid,
                    t.ac,
                    &short(h.due),
                    13,
                    action(Due),
                );
                f.sym(
                    435,
                    380,
                    43,
                    t.ac,
                    t.ink,
                    if h.editing.is_some() { 0xe73e } else { 0xe710 },
                    18,
                    action(Commit),
                );
            }
            4 => self.window_list(&mut f, t),
            _ => {
                let (y, m) = (h.day / 10000, h.day / 100 % 100);
                f.c.text(
                    &format!("{}  {y}", MONTHS[m as usize - 1]),
                    36,
                    126,
                    226,
                    42,
                    18,
                    t.text,
                    1,
                    0,
                );
                f.btn(
                    268,
                    129,
                    104,
                    35,
                    17,
                    t.mid,
                    t.ac,
                    "Сегодня",
                    13,
                    action(Today),
                );
                f.sym(398, 128, 36, t.mid, t.text, 0xe76b, 14, action(Month(-1)));
                f.sym(443, 128, 36, t.mid, t.text, 0xe76c, 14, action(Month(1)));
                for (i, label) in ["ПН", "ВТ", "СР", "ЧТ", "ПТ", "СБ", "ВС"]
                    .iter()
                    .enumerate()
                {
                    f.c.text(label, 32 + i as i32 * 64, 176, 64, 25, 12, t.faint, 1, 1);
                }
                for d in 1..=days(y, m) {
                    let n = d - 1 + offset(y, m);
                    let x = 32 + n % 7 * 64;
                    let top = 202 + (n / 7) * 37;
                    let day = y * 10000 + m * 100 + d;
                    let on = day == today();
                    f.btn(
                        x + 8,
                        top,
                        48,
                        34,
                        17,
                        if on {
                            t.ac
                        } else if day == h.day || self.hover == action(Date(day)) {
                            t.mid
                        } else {
                            t.bg
                        },
                        if on {
                            t.ink
                        } else if n % 7 >= 5 {
                            t.ac
                        } else {
                            t.text
                        },
                        &d.to_string(),
                        14,
                        action(Date(day)),
                    );
                    if h.tasks.iter().any(|t| t.due == day && t.state != 3) {
                        f.c.circle(
                            (x + 32) as f32,
                            (top + 30) as f32,
                            2.,
                            if on { t.ink } else { t.ac },
                        );
                    }
                }
            }
        }
        f
    }
    pub fn board(&self) -> Frame {
        let a = self.area();
        let t = Palette::new(&self.cfg);
        let b = &self.hub;
        let k = (self.dpi * self.cfg.p("BoardSize") as f32 / 100.)
            .min(a.w() as f32 / 316.)
            .min((a.b - self.top()) as f32 / 206.)
            .max(0.15);
        let x = a.l + (a.w() - sc(316, k)) * self.cfg.p("BoardX") / 100;
        let y = self.top() + (a.b - self.top() - sc(206, k)) * self.cfg.p("BoardY") / 100;
        let mut f = Frame::new(x, y, 316, 206, k);
        f.c.card(6, 6, 304, 194, self.cfg.p("Corner"), t.bar);
        f.c.text(&date().day(), 26, 17, 233, 33, 16, t.ac, 1, 0);
        f.c.glyph(0xe76f, 274, 34, 17, t.faint);
        f.hit(8, 6, 301, 49, Act::BoardDrag(false));
        match self.cfg.p("BoardKind") {
            1 => {
                f.c.text(
                    if b.rest {
                        "Перерыв"
                    } else {
                        "Фокус"
                    },
                    26,
                    66,
                    219,
                    30,
                    17,
                    t.faint,
                    1,
                    0,
                );
                f.c.text(&b.stamp(&self.cfg), 24, 92, 192, 69, 51, t.text, 1, 0);
                f.sym(
                    220,
                    93,
                    57,
                    t.ac,
                    t.ink,
                    if b.end > 0 { 0xe769 } else { 0xe768 },
                    23,
                    action(Action::Timer),
                );
            }
            2 => {
                f.c.text(
                    &format!("Задачи  ·  {}", b.pending()),
                    26,
                    57,
                    217,
                    29,
                    15,
                    t.text,
                    1,
                    0,
                );
                f.sym(255, 54, 33, t.mid, t.ac, 0xe710, 15, Act::Hub(2));
                for (i, v) in b.tasks.iter().filter(|v| v.state != 3).take(3).enumerate() {
                    let y = 88 + i as i32 * 29;
                    f.c.circle(33., (y + 14) as f32, 4., t.ac);
                    f.c.text(&v.body, 51, y, 228, 27, 14, t.text, 0, 0);
                }
                f.hit(17, 89, 272, 89, Act::Hub(2));
            }
            _ => {
                f.c.text(
                    &date().clock(self.cfg.on("Twelve")),
                    23,
                    51,
                    259,
                    69,
                    52,
                    t.text,
                    1,
                    0,
                );
                f.c.text(
                    b.next().map_or("Открыть календарь", |v| &v.body),
                    26,
                    123,
                    263,
                    29,
                    15,
                    t.ac,
                    1,
                    0,
                );
                let sub = if self.cfg.on("IslandStats") {
                    format!("ЦП  {}      Память  {}", pct(b.cpu), pct(b.mem))
                } else {
                    format!("Задач  {}", b.pending())
                };
                f.c.text(&sub, 26, 154, 249, 26, 13, t.faint, 0, 0);
                f.hit(22, 60, 250, 114, Act::Hub(3));
            }
        }
        f.c.glyph(0xe799, 284, 177, 15, t.faint);
        f.hit(266, 159, 40, 38, Act::BoardDrag(true));
        f
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calendar_dates() {
        assert_eq!(offset(2024, 1), 0);
        assert_eq!(offset(2026, 12), 1);
        assert_eq!(shift(20240131, 1), 20240229);
        assert_eq!(shift(20261201, 1), 20270101);
        assert!(!valid(20260229));
    }
    #[test]
    fn quick_dates() {
        assert_eq!(due_tag("Тест @завтра", 0, 20261231), ("Тест", 20270101));
        assert_eq!(due_tag("Тест @01.03", 0, 20260228), ("Тест", 20260301));
        assert_eq!(
            due_tag("Тест @29.02.2026", 0, 20260103),
            ("Тест @29.02.2026", 0)
        );
        assert_eq!(due_tag("Тест @tomorrow", 0, 20240228), ("Тест", 20240229));
    }
    #[test]
    fn tasks_roundtrip() {
        let t = vec![Task {
            state: 1,
            due: 20261224,
            body: "Пример 🪴".into(),
        }];
        assert_eq!(parse(&pack(&t)), t);
    }
}
