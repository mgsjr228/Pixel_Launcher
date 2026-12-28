use crate::{
    catalog::{Entry, Win},
    config::*,
    layout, menus,
    platform::*,
    services::*,
    shell, tasks,
    update::profile,
    view::*,
};
use std::{
    fs,
    sync::mpsc::{self, Receiver, Sender},
};
#[derive(Clone)]
pub struct Press {
    pub panel: usize,
    pub hit: Hit,
    pub pt: Pt,
    pub start: i64,
    pub fg: H,
    pub original: String,
    pub pos: Vec<i32>,
    pub opts: (i32, i32),
}
pub struct App {
    pub shortcut: crate::shortcut::Listener,
    pub finder: crate::startdata::Search,
    pub manager: crate::manager::Manager,
    pub picker: Option<Receiver<(Option<String>, bool, bool)>>,
    pub ui: Ui,
    pub hwnd: [H; COUNT],
    pub frame: [Option<Frame>; COUNT],
    pub dirty: [bool; COUNT],
    pub show: [bool; COUNT],
    pub animated: [bool; COUNT],
    pub anim: [Tween; COUNT],
    pub motion: bool,
    pub baseline: Config,
    pub drag: Option<Press>,
    pub dragged: bool,
    pub close: bool,
    pub focus: Option<usize>,
    pub save_at: i64,
    pub last_use: i64,
    pub hovered_at: i64,
    pub hover_panel: usize,
    pub tip_until: i64,
    pub tray: shell::Guard,
    pub bar: shell::Edge,
    pub layout_at: i64,
    pub refresh: i64,
    pub fullscreen: bool,
    pub sleeping: bool,
    pub apps: Receiver<Vec<Entry>>,
    pub send: Sender<Request>,
    pub receive: Receiver<Reply>,
    pub last_status: i64,
    pub last_wave: i64,
    pub hints: bool,
    pub dwell: i64,
    pub away: i64,
    pub from_edge: bool,
    pub prev_fg: H,
    pub old_button: bool,
    pub old_escape: bool,
    pub thumbs: Vec<H>,
    pub next_poll: i64,
    pub signal: H,
    pub pending: Option<(Win, bool, i64, H, bool)>,
    pub last_tick: i64,
    pub qa: bool,
    pub speed: u32,
    pub first: bool,
    pub installing: bool,
    pub retry_tray: i64,
    saved_pins: Option<Vec<String>>,
    pub timer_sec: i64,
    pub unreadable: bool,
}
impl App {
    pub fn new(signal: H, qa: bool) -> Self {
        register();
        let file = profile().join("Pixel.settings");
        let mut first = !file.is_file();
        let cfg = fs::read_to_string(file)
            .ok()
            .and_then(|s| Config::parse(&s, false));
        let unreadable = !first && cfg.is_none();
        let mut cfg = cfg.unwrap_or_default();
        let saved_pins = read_pins(&profile());
        if first || unreadable {
            if let Some(pins) = &saved_pins {
                cfg.pins = pins.clone();
                cfg.other.push("suite=5".into());
                first = false;
            }
        }
        if first {
            cfg.pins = [
                "Microsoft.Windows.Explorer",
                "Chrome",
                "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App",
                "Microsoft.Paint_8wekyb3d8bbwe!App",
                "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify",
                "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App",
            ]
            .map(String::from)
            .to_vec();
        }
        crate::suite::migrate(&mut cfg);
        let baseline = cfg.clone();
        let mut ui = Ui::new(cfg);
        ui.apps.background_icons();
        let hwnd = std::array::from_fn(|i| {
            create(
                TITLES[i],
                matches!(i, DOCK | BAR | TIP | CLOCK | CAP | BOARD),
                matches!(i, CLOCK | TIP),
                matches!(i, DOCK | OPTIONS),
                !matches!(i, CLOCK | OPTIONS | BOARD),
            )
        });
        let (send, receive) = worker();
        let (tx, apps) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(crate::catalog::enumerate());
        });
        let mut anim = [Tween::default(); COUNT];
        anim[DOCK].set(true, time(), 0);
        let mut show = [false; COUNT];
        show[DOCK] = true;
        ui.apps.scan();
        let a = Self {
            shortcut: Default::default(),
            finder: crate::startdata::Search::new(),
            manager: Default::default(),
            picker: None,
            ui,
            hwnd,
            frame: std::array::from_fn(|_| None),
            dirty: [true; COUNT],
            show,
            anim,
            animated: [false; COUNT],
            motion: motion(),
            baseline,
            drag: None,
            dragged: false,
            close: false,
            focus: None,
            save_at: 0,
            last_use: time(),
            hovered_at: 0,
            hover_panel: COUNT,
            tip_until: 0,
            tray: Default::default(),
            bar: shell::Edge {
                h: hwnd[BAR],
                ..Default::default()
            },
            layout_at: 0,
            refresh: 0,
            fullscreen: false,
            sleeping: false,
            apps,
            send,
            receive,
            last_status: 0,
            last_wave: 0,
            hints: false,
            dwell: -1,
            away: -1,
            from_edge: false,
            prev_fg: 0,
            old_button: false,
            old_escape: false,
            thumbs: vec![],
            next_poll: 0,
            signal,
            pending: None,
            last_tick: time(),
            qa,
            speed: 0,
            first,
            installing: false,
            retry_tray: 0,
            saved_pins,
            timer_sec: 0,
            unreadable,
        };
        unsafe {
            tasks::listen(hwnd[DOCK]);
        }
        a
    }
    pub fn sync(&mut self) {
        if self.qa {
            self.dirty.fill(true);
            self.layout_at = 0;
            return;
        }
        let screen = self.ui.cfg.screen.clone();
        let screens = monitors();
        if screens.is_empty() {
            return;
        }
        let (id, m) = *screens
            .iter()
            .find(|(_, m)| m.name() == screen)
            .unwrap_or(&screens[0]);
        self.ui.screens = screens;
        self.ui.screen = m;
        self.ui.dpi = scale_for(id);
        self.motion = motion();
        let p = &self.ui.cfg;
        self.bar.set(
            m,
            sc(p.p("BarHeight"), self.ui.bar_factor()),
            !self.qa && !p.on("HideBar") && p.on("ReserveTop"),
        );
        self.ui.screen = monitor(id).unwrap_or(m);
        self.ui.reserved = self.bar.slot.map(|a| a.t);
        self.show[BAR] = !p.on("HideBar") && !self.fullscreen;
        self.show[CLOCK] = p.on("Clock") && !self.fullscreen;
        self.dirty.fill(true);
        self.layout_at = 0;
    }
    fn remember_pins(&mut self) {
        if self.qa || self.unreadable || self.saved_pins.as_ref() == Some(&self.ui.cfg.pins) {
            return;
        }
        if write_pins(&profile(), &self.ui.cfg.pins).is_ok() {
            self.saved_pins = Some(self.ui.cfg.pins.clone());
        } else {
            self.toast("Не удалось записать резервную копию значков");
        }
    }
    pub fn save(&mut self) {
        self.save_at = 0;
        if self.qa || self.unreadable {
            return;
        }
        self.remember_pins();
        let path = profile().join("Pixel.settings");
        if write(&path, self.ui.cfg.serialize(false).as_bytes()).is_err() {
            self.toast("Не удалось сохранить настройки");
        } else {
            pixel_files::notify_style();
        }
    }
    pub fn changed(&mut self, key: &str) {
        if key == "PinnedFirst" {
            // A user edit before AppsFolder completes supersedes first-run pin lookup.
            self.first = false;
        }
        self.start_options(key);
        self.save_at = time() + 300;
        self.dirty.fill(true);
        if matches!(
            key,
            "HideBar" | "BarHeight" | "ReserveTop" | "Scale" | "Clock" | "screen" | "all"
        ) {
            self.sync();
        }
        if matches!(key, "PinnedFirst" | "Columns" | "all") {
            self.ui.filter();
        }
        if matches!(key, "PinnedFirst" | "all") {
            self.save();
        }
        if matches!(key, "Level" | "all") && self.ui.cfg.on("Level") {
            let _ = self.send.send(Request::Light(None));
        }
        if matches!(key, "Motion" | "all") && !self.moving() {
            for i in 0..COUNT {
                self.anim[i].set(self.show[i], time(), 0);
            }
        }
    }
    pub fn moving(&self) -> bool {
        self.motion && self.ui.cfg.on("Motion")
    }
    pub fn set(&mut self, i: usize, v: bool) {
        if self.show[i] == v {
            return;
        }
        self.show[i] = v;
        if i == SHADE && !v {
            self.ui.tile_flow = Default::default();
        }
        if i == START && !v {
            self.ui.startup.wheel.clear();
            self.ui.startup.invalidate_layout();
            self.finder.submit(String::new(), vec![], false);
            self.ui.startup.drop_hint = None;
        }
        if i < 3 || i == HUB {
            let ms = if !self.moving() {
                0
            } else {
                match i {
                    HUB => self.ui.cfg.p("IslandSpeed"),
                    DOCK => {
                        if v {
                            205
                        } else {
                            182
                        }
                    }
                    START => sc(self.ui.cfg.p("StartDuration"), if v { 1. } else { 0.85 }),
                    _ => self.ui.cfg.p("Duration"),
                }
            };
            self.anim[i].set(v, time(), ms);
        }
        if i == CHOICE {
            self.clear_thumbs();
        }
        self.dirty[i] = true;
        if self.focus == Some(i) && !v {
            self.focus = None;
        }
    }
    pub fn clear_thumbs(&mut self) {
        for th in self.thumbs.drain(..) {
            unsafe {
                DwmUnregisterThumbnail(th);
            }
        }
    }
    pub fn dismiss(&mut self) {
        for i in [CHOICE, MENU, START, SHADE, TIP, HUB] {
            self.set(i, false);
        }
        self.from_edge = false;
        self.last_use = time();
    }
    pub fn open(&mut self, i: usize, focus: bool) {
        if i != HUB && i != TIP {
            self.set(HUB, false);
        }
        if i == HUB {
            self.set(SHADE, false);
            self.set(START, false);
            self.ui.hub.peek = !focus;
            self.ui.hub.away = 0;
            self.ui.hub.favs = pixel_files::favorites();
            if self.ui.cfg.on("IslandMedia") {
                let _ = self.send.send(Request::Player(0));
            }
        }
        if i == START {
            self.set(SHADE, false);
            self.ui.query.clear();
            self.start_open();
            self.ui.filter();
            self.set(DOCK, true);
        }
        if i == SHADE {
            self.set(START, false);
            self.ui.editing = false;
            self.ui.scroll[SHADE] = 0;
            self.ui.page = 0;
            self.from_edge = !focus;
            self.prev_fg = foreground();
            self.away = 0;
            if self.ui.cfg.on("Level") {
                let _ = self.send.send(Request::Light(None));
            }
            let _ = self.send.send(Request::Radio);
            if self.ui.cfg.p("Media") != 2 {
                let _ = self.send.send(Request::Player(0));
            }
        }
        if i == OPTIONS {
            if !self.qa {
                self.ui.login = crate::login::Startup::current().is_ok_and(|s| s.enabled());
            }
            self.dismiss();
            if !self.show[i] {
                self.baseline = self.ui.cfg.clone();
                self.ui.field = 0;
                self.ui.opts_pos = None;
            }
        }
        if i != MENU {
            self.set(MENU, false);
        }
        if i != CHOICE {
            self.set(CHOICE, false);
        }
        self.set(TIP, false);
        self.set(i, true);
        self.dirty[i] = true;
        if focus {
            self.focus = Some(i);
        }
    }
    pub fn toast(&mut self, s: &str) {
        self.ui.tip = s.into();
        self.ui.toast = true;
        self.tip_until = time() + 2200;
        self.dirty[TIP] = true;
        self.set(TIP, true);
    }
    pub fn menu(&mut self, id: &str, p: Pt) {
        self.ui.at = p;
        self.ui.startup.menu_key = None;
        self.ui.startup.menu_start = self.show[START];
        self.ui.menu_id = id.into();
        self.open(MENU, true);
    }
    pub fn draw(&mut self, i: usize) -> Frame {
        match i {
            CAP => self.ui.capsule(),
            HUB => self.ui.hub_frame(),
            BOARD => self.ui.board(),
            DOCK => {
                self.ui.dock_flow.animate = self.moving();
                self.ui.dock()
            }
            SHADE => {
                self.ui.tile_flow.animate = self.moving();
                self.ui.shade()
            }
            START => self.ui.start(),
            BAR => self.ui.bar(),
            CLOCK => self.ui.clock(),
            OPTIONS => self.ui.options(),
            MENU => self.ui.menu(),
            CHOICE => self.ui.choice(),
            _ => self.ui.tip(),
        }
    }
    pub fn render(&mut self, now: i64) {
        if self.show[START] && self.ui.startup.wheel.due(now, self.moving()) {
            let max = self.frame[START].as_ref().map_or(0, |f| f.scroll);
            let animate = self.moving();
            let pos = self.ui.startup.wheel.advance(now, max, animate);
            if self.ui.scroll[START] != pos {
                self.ui.scroll[START] = pos;
                self.dirty[START] = true;
            }
        }
        for i in [
            CLOCK, BOARD, BAR, CAP, DOCK, OPTIONS, START, SHADE, HUB, CHOICE, MENU, TIP,
        ] {
            let h = self.hwnd[i];
            let ongoing = (i < 3 || i == HUB) && self.anim[i].running(now);
            if !self.show[i] && !ongoing {
                if visible(h) {
                    hide(h);
                    if i == START {
                        self.last_use = now;
                    }
                }
                continue;
            }
            if !self.dirty[i] && !ongoing && !self.animated[i] && self.focus != Some(i) {
                continue;
            }
            if self.dirty[i] || self.frame[i].is_none() {
                if i == CHOICE {
                    self.clear_thumbs();
                }
                let mut f = if i == START {
                    self.ui.start_with(self.frame[START].take())
                } else {
                    self.draw(i)
                };
                if matches!(i, OPTIONS | SHADE) && self.ui.scroll[i] > f.scroll {
                    self.ui.scroll[i] = f.scroll;
                    f = self.draw(i);
                }
                f.c.flush();
                self.frame[i] = Some(f);
            }
            let f = self.frame[i].as_ref().unwrap();
            let (pos, opacity) = if i < 3 || i == HUB {
                self.anim[i].sample(now)
            } else {
                (1., 1.)
            };
            let shift = match i {
                DOCK => sc(self.ui.area().b - f.y + 6, 1. - pos),
                SHADE => -sc(f.c.h - sc(12, f.k), 1. - pos),
                HUB => sc(if self.ui.docked() { 60 } else { -38 }, (1. - pos) * f.k),
                START => sc(52, (1. - pos) * f.k),
                _ => 0,
            };
            let alpha = if i == DOCK {
                255
            } else {
                (opacity * 255.) as u8
            };
            let mut y = f.y;
            let offset = if i == START {
                y += shift;
                0
            } else {
                shift
            };
            let ok = present(
                h,
                &f.c,
                if self.qa { -16000 } else { f.x },
                if self.qa { -16000 } else { y },
                offset,
                alpha,
                !matches!(i, CLOCK | OPTIONS | BOARD),
            );
            if !ok && i == DOCK {
                self.close = true;
                break;
            }
            if i == CLOCK || i == BOARD {
                unsafe {
                    SetWindowPos(h, 1, 0, 0, 0, 0, 0x13);
                }
            }
            if i == CHOICE && self.ui.cfg.on("Live") {
                self.thumbs = menus::thumbnails(h, f);
            }
            if self.focus == Some(i) {
                if !self.qa {
                    activate(h);
                }
                self.focus = None;
            }
            self.dirty[i] = false;
            self.animated[i] = ongoing;
        }
    }
    pub fn hit(&self, i: usize, p: Pt) -> Option<Hit> {
        if i >= COUNT || !self.show[i] {
            return None;
        }
        self.frame[i].as_ref()?.point(p)
    }
    fn under(&self, p: Pt) -> usize {
        for i in [
            MENU, CHOICE, HUB, SHADE, START, OPTIONS, DOCK, CAP, BAR, BOARD,
        ] {
            if self.show[i]
                && visible(self.hwnd[i])
                && !iconic(self.hwnd[i])
                && bounds(self.hwnd[i]).has(p.x, p.y)
            {
                return i;
            }
        }
        COUNT
    }
    fn hover(&mut self, p: Pt, i: usize, now: i64) -> bool {
        let act = if i == START && self.ui.startup.wheel.running() {
            self.hovered_at = now;
            Act::None
        } else {
            self.hit(i, p).map(|a| a.a).unwrap_or(Act::None)
        };
        if i != self.hover_panel || act != self.ui.hover {
            for k in [self.hover_panel, i] {
                if k < COUNT {
                    self.dirty[k] = true;
                }
            }
            self.ui.hover = act;
            self.hover_panel = i;
            self.hovered_at = now;
            self.hints = false;
            if !self.ui.toast {
                self.set(TIP, false);
            }
        }
        if self.ui.cfg.on("Hints")
            && !self.hints
            && self.drag.is_none()
            && now - self.hovered_at >= 530
            && !self.show[MENU]
            && !self.ui.toast
        {
            self.hints = true;
            if let Some(hit) = self.hit(i, p) {
                if !hit.tip.is_empty() {
                    self.ui.tip = hit.tip;
                    self.ui.tip_at = p;
                    self.tip_until = now + 3600;
                    self.dirty[TIP] = true;
                    self.set(TIP, true);
                }
            }
        }
        if self.show[TIP] && now >= self.tip_until {
            self.set(TIP, false);
            self.ui.toast = false;
        }
        let on = |a: &Act| match a {
            Act::Dock(s) => Some(s.clone()),
            Act::Start => Some(String::new()),
            _ => None,
        };
        let hovered = on(&self.ui.hover);
        let pressed = on(&self.ui.pressed);
        if let Some(k) = pressed.as_ref().or(hovered.as_ref()) {
            self.ui.scales.entry(k.clone()).or_insert(1.);
        }
        let amount = self.ui.cfg.p("Hover") as f32 / 100.;
        let dt = (now - self.last_tick).clamp(1, 120) as f32;
        let k = if self.moving() {
            1. - (-dt / 32.).exp()
        } else {
            1.
        };
        let held = self
            .drag
            .as_ref()
            .is_some_and(|p| now - p.start >= self.ui.cfg.p("Hold") as i64);
        let mut rescaling = false;
        self.ui.scales.retain(|id, scale| {
            let target = if Some(id) == pressed.as_ref() {
                if held {
                    1. + (amount * 1.5).min(0.15)
                } else {
                    0.94
                }
            } else if pressed.is_none() && Some(id) == hovered.as_ref() {
                1. + amount
            } else {
                1.
            };
            if *scale != target {
                *scale += k * (target - *scale);
                if (target - *scale).abs() < 0.003 {
                    *scale = target;
                }
                rescaling |= *scale != target;
                self.dirty[DOCK] = true;
            }
            *scale != 1.
        });
        rescaling
    }
    fn edges(&mut self, p: Pt, i: usize, now: i64) {
        let s = self.ui.screen.bounds;
        let a = self.ui.area();
        let (_, _, width, k, x, y) = self.ui.dock_dims();
        let in_dock = p.x >= x + sc(17, k)
            && p.x < x + sc(width - 17, k)
            && p.y < s.b
            && if self.show[DOCK] {
                p.y >= y + sc(6, k)
            } else {
                p.y == s.b - 1
            };
        let busy = self.show[HUB]
            || self.show[START]
            || self.show[CHOICE]
            || self.show[MENU]
            || self.drag.is_some();
        let should = self.ui.cfg.on("Full") && self.sleeping;
        let action = layout::dock(
            (!self.show[DOCK]) as i32,
            (!should || busy || in_dock) as i32,
            now - self.last_use,
        );
        if action == 1 {
            self.last_use = now;
            self.set(DOCK, true);
        } else if action < 0 {
            self.set(DOCK, false);
        }
        let esc = key(27);
        let mouse = key(1) || key(2);
        if esc && !self.old_escape && self.from_edge {
            self.set(SHADE, false);
            self.from_edge = false;
        }
        if mouse && !self.old_button && self.drag.is_none() {
            if i == COUNT {
                self.dismiss();
            } else if i != MENU {
                self.set(MENU, false);
                if i != CHOICE {
                    self.set(CHOICE, false);
                }
            }
        }
        if esc && !self.old_escape && self.show[HUB] {
            self.set(HUB, false);
        }
        self.old_escape = esc;
        self.old_button = mouse;
        if self.show[HUB] || i == CAP || !self.ui.cfg.on("HideBar") || self.picker.is_some() {
            self.dwell = -1;
            return;
        }
        let (sx, sy, sh, sk) = self.ui.shade_dims();
        let area = match self.ui.cfg.p("EdgeArea") {
            2 => true,
            0 => {
                if self.ui.cfg.on("Side") {
                    p.x >= s.r - sc(96, self.ui.dpi)
                } else {
                    p.x < s.l + sc(96, self.ui.dpi)
                }
            }
            _ => {
                if self.ui.cfg.on("Side") {
                    p.x >= sx
                } else {
                    p.x < sx + sc(396, sk)
                }
            }
        };
        let near = area && s.has(p.x, p.y) && p.y - s.t < self.ui.cfg.p("EdgeDepth");
        let old = self.dwell;
        let blocked = busy || mouse || esc || self.show[SHADE];
        self.dwell = layout::dwell(
            old,
            near as i32,
            blocked as i32,
            now,
            self.ui.cfg.p("EdgeDelay"),
        );
        if !blocked && old != -2 && self.dwell == -2 {
            self.open(SHADE, false);
        }
        if self.from_edge && self.show[SHADE] {
            let inside = near
                || p.x >= sx && p.x < sx + sc(396, sk) && p.y >= a.t && p.y < sy + sc(sh + 20, sk);
            if inside || busy || self.ui.editing {
                self.away = 0;
            } else if self.away == 0 {
                self.away = now;
            }
            if self.away > 0 && now - self.away >= self.ui.cfg.p("EdgeClose") as i64 {
                self.set(SHADE, false);
                self.from_edge = false;
            }
        }
    }
    fn poll(&mut self, now: i64) {
        self.check_file();
        self.poll_start();
        let icons = self.ui.apps.receive_icons();
        if !icons.is_empty() {
            if self.show[START] {
                self.dirty[START] = true;
            }
            if icons
                .iter()
                .any(|id| self.ui.cfg.pins.contains(id) || self.ui.apps.running.contains(id))
            {
                self.dirty[DOCK] = true;
                self.dirty[HUB] = true;
                self.dirty[CHOICE] = true;
            }
            self.dirty[MENU] = true;
        }
        if self.signal != 0 && unsafe { WaitForSingleObject(self.signal, 0) } == 0 {
            self.open(OPTIONS, true);
        }
        if self.drag.is_none()
            && !self.ui.startup.wheel.running()
            && self
                .apps
                .try_recv()
                .map(|items| {
                    self.ui.apps.add(items);
                    if self.first {
                        let apps = &self.ui.apps;
                        let mut pins = Vec::new();
                        for default in &self.ui.cfg.pins {
                            let prefix = default.split('_').next().unwrap_or(default);
                            let found = apps
                                .catalog
                                .iter()
                                .find(|id| id.starts_with(prefix))
                                .or_else(|| {
                                    apps.catalog
                                        .iter()
                                        .find(|id| default == "Chrome" && id.starts_with("MSEdge"))
                                });
                            if let Some(id) = found {
                                if !pins.contains(id) {
                                    pins.push(id.clone());
                                }
                            }
                        }
                        if !pins.is_empty() {
                            self.ui.cfg.pins = pins;
                            self.baseline.pins = self.ui.cfg.pins.clone();
                        }
                        self.first = false;
                        self.save_at = now + 300;
                    }
                    self.remember_pins();
                    self.ui.apps.scan();
                    self.got_apps();
                    let scroll = self.ui.scroll[START];
                    self.ui.filter();
                    if self.show[START] {
                        self.ui.scroll[START] = scroll;
                    }
                })
                .is_ok()
        {
            self.dirty.fill(true);
        }
        if now >= self.refresh && self.drag.is_none() && !self.ui.startup.wheel.running() {
            self.refresh = now + if self.fullscreen { 1400 } else { 850 };
            if self.ui.apps.scan() {
                self.dirty[HUB] = true;
                self.dirty[DOCK] = true;
                self.dirty[BAR] = true;
                self.dirty[CAP] = true;
                if self.show[CHOICE] {
                    self.dirty[CHOICE] = true;
                }
            }
        }
        self.manager.finish(now);
        if now >= self.next_poll {
            self.next_poll = now + 280;
            let s = self.ui.screen.bounds;
            let full =
                self.ui.cfg.on("Full") && unsafe { tasks::fullscreen(s.l, s.t, s.r, s.b) != 0 };
            self.sleeping = full || self.ui.apps.maximized(self.ui.screen);
            if self.fullscreen != full {
                self.fullscreen = full;
                if full {
                    self.dismiss();
                }
            }
            let bar_blocked = self.bar.slot.is_none()
                && self.ui.cfg.on("BarAuto")
                && self
                    .ui
                    .apps
                    .running
                    .iter()
                    .flat_map(|k| &self.ui.apps.entries[k].windows)
                    .any(|a| {
                        if iconic(a.h) {
                            return false;
                        }
                        let mut r = Rect::default();
                        (unsafe {
                            DwmGetWindowAttribute(a.h, 9, (&mut r as *mut Rect).cast(), 16) == 0
                        }) && r.t < self.ui.top() - 1
                            && r.b > self.ui.area().t
                            && r.l < s.r
                            && r.r > s.l
                    });
            self.set(BAR, !full && !self.ui.cfg.on("HideBar") && !bar_blocked);
            self.set(CLOCK, !full && self.ui.cfg.on("Clock"));
            if self.tray.active() && self.tray.moved_or_retired(self.monitor_id()) {
                self.tray.release();
                self.ui.tray = false;
                self.retry_tray = now + 1600;
                self.sync();
            } else if self.tray.active() && !self.tray.pulse() {
                self.ui.tray = false;
                self.retry_tray = 0;
                self.sync();
            }
            if !self.qa && self.retry_tray > 0 && now >= self.retry_tray && !full {
                self.retry_tray = 0;
                if shell::enabled() {
                    self.sync();
                    if unsafe { GetShellWindow() } == 0 {
                        self.retry_tray = now + 3500;
                    } else if visible(self.hwnd[DOCK]) {
                        self.ui.tray = self.tray.start(self.monitor_id());
                        self.sync();
                        if !self.ui.tray {
                            self.toast("Панель Windows оставлена на месте");
                        }
                    } else {
                        self.retry_tray = now + 1800;
                    }
                }
            }
            if !self.qa && self.ui.channel.poll() {
                self.dirty[OPTIONS] = true;
            }
            if let Some((win, min, at, fg, retried)) = self.pending.clone() {
                let active = foreground();
                let same =
                    fg == active || active == 0 || win.call(1, active) || active == self.hwnd[DOCK];
                if now - at >= 520
                    || !win.call(0, 0)
                    || !same
                    || iconic(win.h) == min && (min || win.call(1, active))
                {
                    self.pending = None;
                } else if now - at >= 120 && !retried {
                    win.call(if min { 3 } else { 4 }, 0);
                    self.pending = Some((win, min, at, fg, true));
                }
            }
            let active = foreground();
            if !self.qa && active != 0 && !self.hwnd.contains(&active) && self.drag.is_none() {
                if self.show[START]
                    && self.ui.startup.retry_focus
                    && now - self.ui.startup.last_shown < 350
                    && !key(1)
                    && !key(2)
                {
                    self.ui.startup.retry_focus = false;
                    self.focus = Some(START);
                } else if self.show[START]
                    || self.show[MENU]
                    || self.show[CHOICE]
                    || self.show[SHADE] && (!self.from_edge || active != self.prev_fg)
                {
                    self.dismiss();
                }
            }
        }
        if now - self.timer_sec >= 1000
            && (!self.ui.startup.wheel.running() || now - self.timer_sec > 2600)
        {
            self.timer_sec = now;
            self.hub_second(now);
            self.dirty[BAR] = true;
            self.dirty[CLOCK] = true;
            if self.ui.docked() && self.show[DOCK] {
                self.dirty[DOCK] = true;
            }
            if self.show[SHADE] || self.show[BAR] {
                if self.drag.is_none() {
                    (self.ui.vol, self.ui.mute) = volume(None, false);
                }
                self.ui.online = connected();
                if self.show[SHADE] {
                    self.dirty[SHADE] = true;
                    if self.ui.cfg.p("Media") != 2 {
                        let _ = self.send.send(Request::Player(0));
                    }
                    if now - self.last_status >= 8000 {
                        self.last_status = now;
                        let _ = self.send.send(Request::Radio);
                        if self.ui.cfg.on("Level") {
                            let _ = self.send.send(Request::Light(None));
                        }
                    }
                }
            }
        }
        while let Ok(reply) = self.receive.try_recv() {
            match reply {
                Reply::Radio(on) => self.ui.bt = on,
                Reply::Light(n) => {
                    if self.drag.is_none() {
                        self.ui.light = n;
                    }
                }
                Reply::Player(m) => {
                    if let Some(v) = &m {
                        if self
                            .ui
                            .media
                            .as_ref()
                            .is_none_or(|old| old.title != v.title || old.artist != v.artist)
                        {
                            if let Some((art, color)) = crate::paint::Image::cover(&v.art) {
                                self.ui.art = Some(art);
                                self.ui.artcolor = color;
                            } else {
                                self.ui.art = None;
                                self.ui.artcolor = 0xffffd5b9;
                            }
                        }
                    } else {
                        self.ui.art = None;
                        self.ui.artcolor = 0xffffd5b9;
                    }
                    self.ui.media = m;
                    if self.ui.docked() {
                        self.dirty[DOCK] = true;
                    }
                    self.dirty[CAP] = true;
                    self.dirty[HUB] = true;
                }
            }
            self.dirty[SHADE] = true;
        }
        if self.show[DOCK] && self.ui.dock_flow.active {
            self.dirty[DOCK] = true;
        }
        if self.show[SHADE] && self.ui.editing && self.ui.tile_flow.active {
            self.dirty[SHADE] = true;
        }
        if self.show[SHADE] && now - self.last_wave >= 32 {
            let wave = self.moving()
                && self.ui.cfg.on("Wave")
                && self.ui.media.as_ref().is_some_and(|m| m.playing)
                && self.ui.cfg.p("Media") != 2;
            if wave || self.ui.wave > 0. {
                self.ui.wave = (self.ui.wave + if wave { 0.21 } else { -0.21 }).clamp(0., 1.);
                self.dirty[SHADE] = true;
            }
            self.last_wave = now;
        }
        if self.ui.active_switch.is_some() {
            self.dirty[OPTIONS] = true;
            if self.ui.active_switch.is_some_and(|s| now - s.1 >= 130) {
                self.ui.active_switch = None;
            }
        }
    }
    pub fn tick(&mut self) {
        let now = time();
        if self.layout_at != 0 && now >= self.layout_at {
            self.sync();
        }
        self.poll(now);
        let p = cursor();
        let i = self.under(p);
        let rescaling = self.hover(p, i, now);
        self.edges(p, i, now);
        self.hub_tick(i, p, now);
        if self.drag.is_some() {
            self.drag_move(p, now);
        }
        if self.save_at != 0 && now >= self.save_at && self.drag.is_none() {
            self.save();
        }
        self.render(now);
        let active = (self.show[SHADE] && self.ui.editing && self.ui.tile_flow.active)
            || self.ui.startup.wheel.running()
            || self.drag.is_some()
            || self.anim.iter().any(|a| a.running(now))
            || self.ui.active_switch.is_some()
            || (self.show[DOCK] && self.ui.dock_flow.active)
            || rescaling;
        let ms = if active {
            15
        } else if self.show[SHADE] || self.ui.cfg.on("HideBar") || self.sleeping {
            32
        } else {
            63
        };
        if ms != self.speed {
            self.speed = ms;
            timer(self.hwnd[DOCK], ms);
        }
        self.last_tick = now;
    }
    pub fn set_login(&mut self, on: bool) -> bool {
        let link = if self.qa {
            std::env::current_exe()
                .map(|p| crate::login::Startup::in_dir(profile().join("Startup"), p))
        } else {
            crate::login::Startup::current()
        };
        let result = link.and_then(|s| {
            s.set(on)?;
            if s.enabled() == on {
                Ok(())
            } else {
                Err(std::io::ErrorKind::InvalidData.into())
            }
        });
        let ok = result.is_ok();
        if ok {
            self.ui.login = on;
        } else if result.is_err_and(|e| e.kind() == std::io::ErrorKind::AlreadyExists) {
            self.toast("Ярлык занят. Отключите автозапуск в прежней копии");
        } else {
            self.toast("Не удалось изменить ярлык автозапуска");
        }
        self.dirty[OPTIONS] = true;
        ok
    }
    pub fn start(&mut self, options: bool) {
        self.sync();
        self.shortcut_settings();
        self.render(time());
        if self.close {
            return;
        }
        if !self.qa && !self.first {
            self.remember_pins();
        }
        if !self.qa && visible(self.hwnd[DOCK]) {
            if self.installing {
                self.set_login(true);
                self.save();
            }
            if self.installing || shell::enabled() {
                self.ui.tray = self.tray.start(self.monitor_id());
                self.sync();
                if self.ui.tray && self.installing {
                    shell::consent(true);
                }
                if !self.ui.tray {
                    if shell::enabled() {
                        self.retry_tray = time() + 2500;
                    }
                    self.toast("Панель Windows оставлена на месте");
                }
            }
        }
        if options {
            self.open(OPTIONS, true);
        }
        if self.unreadable {
            self.toast("Профиль не прочитан. Исходный файл сохранён");
        }
        self.tick();
    }
    pub fn monitor_id(&self) -> H {
        self.ui
            .screens
            .iter()
            .find(|s| s.1.name() == self.ui.screen.name())
            .map_or(0, |s| s.0)
    }
    pub fn run(&mut self) {
        while !self.close {
            let Some(event) = wait() else {
                break;
            };
            if let Some(e) = event {
                self.event(e);
                self.render(time());
            } else if time() > self.last_tick {
                self.tick();
            }
        }
    }
}
impl Drop for App {
    fn drop(&mut self) {
        self.clear_thumbs();
        unsafe {
            tasks::listen(0);
        }
        self.bar.release();
        self.tray.release();
        if self.save_at > 0 {
            self.save();
        }
        for h in self.hwnd {
            hide(h);
        }
    }
}
