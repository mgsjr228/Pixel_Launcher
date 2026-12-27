use crate::{bench::Bench, data::*, ops::*, paint::Canvas, win::*};
use std::{
    collections::{BTreeSet, HashMap},
    path::{Path, PathBuf},
    sync::atomic::Ordering::Relaxed,
    time::Instant,
};
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum A {
    #[default]
    None,
    Home,
    Go(PathBuf),
    GoTab(PathBuf),
    Favorite(PathBuf),
    NewTab,
    NewWindow,
    Duplicate(usize),
    TabWindow(usize),
    Reopen,
    Settings,
    Customize(usize, u8),
    PrefPage(u8),
    Side,
    DockPin(PathBuf),
    Associations,
    Separate,
    Shortcut,
    CreateText,
    Info,
    OpenWith,
    WindowsFolder,
    Bin,
    Tab(usize),
    Close(usize),
    Back,
    Forward,
    Up,
    Refresh,
    Path,
    Find,
    Clear,
    Theme,
    Min,
    Max,
    Exit,
    Item(usize),
    Blank,
    Sort(Sort),
    SortMenu,
    Grid(bool),
    More,
    Create,
    Open,
    NewAt,
    Copy,
    Cut,
    Paste,
    Recycle,
    Rename,
    Pin,
    CopyPath,
    Hidden,
    OK,
    Cancel,
    Scroll,
    Stop,
    Popup,
    Field,
}
pub struct Hit {
    pub r: Rect,
    pub a: A,
}
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Focus {
    #[default]
    List,
    Path,
    Search,
    Field,
    Tools,
}
#[derive(Default)]
pub struct Edit {
    pub text: String,
    pub cursor: usize,
    pub anchor: usize,
}
impl Edit {
    pub fn set(&mut self, s: String, all: bool) {
        self.cursor = s.chars().count();
        self.anchor = if all { 0 } else { self.cursor };
        self.text = s;
    }
    fn range(&self) -> std::ops::Range<usize> {
        let byte = |n| {
            self.text
                .char_indices()
                .nth(n)
                .map_or(self.text.len(), |p| p.0)
        };
        byte(self.cursor.min(self.anchor))..byte(self.cursor.max(self.anchor))
    }
    pub fn selected(&self) -> String {
        self.text[self.range()].to_owned()
    }
    pub fn add(&mut self, s: &str) {
        let s = s
            .chars()
            .filter(|c| !c.is_control())
            .take(32767)
            .collect::<String>();
        let start = self.anchor.min(self.cursor);
        self.text.replace_range(self.range(), &s);
        self.cursor = start + s.chars().count();
        self.anchor = self.cursor;
    }
    pub fn key(&mut self, h: H, n: usize, ctrl: bool, shift: bool) -> bool {
        let len = self.text.chars().count();
        match n {
            65 if ctrl => {
                self.anchor = 0;
                self.cursor = len;
            }
            67 | 88 if ctrl => {
                if self.cursor != self.anchor {
                    copy_text(h, &self.selected());
                    if n == 88 {
                        self.add("");
                    }
                }
            }
            86 if ctrl => self.add(&paste_text(h)),
            8 | 46 => {
                if self.cursor == self.anchor {
                    self.anchor = if n == 8 {
                        self.cursor.saturating_sub(1)
                    } else {
                        (self.cursor + 1).min(len)
                    };
                }
                self.add("");
            }
            37 | 39 | 35 | 36 => {
                self.cursor = match n {
                    36 => 0,
                    35 => len,
                    37 | 39 if ctrl => {
                        let chars: Vec<_> = self.text.chars().collect();
                        let sep = |c: char| {
                            c.is_whitespace() || matches!(c, '/' | '\\' | '.' | '-' | '_')
                        };
                        let mut k = self.cursor;
                        if n == 37 {
                            while k > 0 && sep(chars[k - 1]) {
                                k -= 1;
                            }
                            while k > 0 && !sep(chars[k - 1]) {
                                k -= 1;
                            }
                        } else {
                            while k < len && !sep(chars[k]) {
                                k += 1;
                            }
                            while k < len && sep(chars[k]) {
                                k += 1;
                            }
                        }
                        k
                    }
                    37 if !shift && self.cursor != self.anchor => self.anchor.min(self.cursor),
                    39 if !shift && self.cursor != self.anchor => self.anchor.max(self.cursor),
                    37 => self.cursor.saturating_sub(1),
                    _ => (self.cursor + 1).min(len),
                };
                if !shift {
                    self.anchor = self.cursor;
                }
            }
            _ => return false,
        }
        true
    }
}
#[derive(Default, Clone)]
pub struct Visit {
    pub path: Option<PathBuf>,
    pub query: String,
    pub scroll: i32,
    pub saved: Vec<std::ffi::OsString>,
}
#[derive(Default, Clone)]
pub struct Tab {
    pub saved: Vec<std::ffi::OsString>,
    pub path: Option<PathBuf>,
    pub back: Vec<Visit>,
    pub next: Vec<Visit>,
    pub query: String,
    pub sort: Sort,
    pub desc: bool,
    pub grid: bool,
    pub scroll: i32,
}
#[derive(Clone)]
pub struct Row(pub u32, pub String, pub A);
pub struct Popup {
    pub x: i32,
    pub y: i32,
    pub rows: Vec<Row>,
    pub active: usize,
}
#[derive(Clone)]
pub enum Modal {
    Settings,
    ConfirmDefault(bool),
    CreateText,
    Create,
    Rename(PathBuf),
    Delete(Vec<PathBuf>),
    Drop(Vec<PathBuf>, PathBuf, bool),
    Error(String),
}
pub struct Active {
    pub phase: isize,
    pub reveal: Option<PathBuf>,
    pub state: Status,
    pub label: &'static str,
    pub seq: u32,
}
#[derive(Default)]
pub struct Geometry {
    pub side: i32,
    pub body: Rect,
    pub cols: i32,
    pub step: i32,
    pub max: i32,
    pub thumb: Rect,
    pub track: Rect,
    pub editor: Rect,
    pub aside_max: i32,
}
pub struct Rubber {
    pub start: (i32, i32),
    pub pos: (i32, i32),
    pub base: BTreeSet<usize>,
    pub active: bool,
}
pub struct App {
    pub settings_tab: u8,
    pub rubber: Option<Rubber>,
    pub external: Vec<PathBuf>,
    pub pointer: (i32, i32),
    pub caret_drag: bool,
    pub hint: String,
    pub last_item: Option<usize>,
    pub testing: bool,
    pub reveal: Option<std::ffi::OsString>,
    pub scroll_to: Option<usize>,
    pub watcher: Option<crate::watch::Watch>,
    pub serial: u64,
    pub notify: bool,
    pub background: bool,
    pub integrated: bool,
    pub registered: bool,
    pub prefix: String,
    pub typed: u64,
    pub changing: bool,
    pub hotkey: bool,
    pub closed: Vec<Tab>,
    pub frames: u64,
    pub initial: f64,
    pub startup: f64,
    pub h: H,
    pub w: i32,
    pub ht: i32,
    pub k: f32,
    pub canvas: Option<Canvas>,
    pub hits: Vec<Hit>,
    pub geo: Geometry,
    pub tabs: Vec<Tab>,
    pub tab: usize,
    pub prefs: Prefs,
    pub accent: u32,
    pub places: Vec<Place>,
    pub disks: Vec<Place>,
    pub aside: i32,
    pub files: Vec<File>,
    pub list: Vec<usize>,
    pub sel: BTreeSet<usize>,
    pub cursor: usize,
    pub anchor: usize,
    pub preserve: Vec<std::ffi::OsString>,
    pub readers: Readers,
    pub pending: Option<u64>,
    pub count: usize,
    pub skipped: usize,
    pub error: String,
    pub work: Option<Active>,
    pub toast: String,
    pub popup: Option<Popup>,
    pub modal: Option<Modal>,
    pub hover: A,
    pub pressed: A,
    pub origin: (i32, i32),
    pub dragging: bool,
    pub thumb_y: i32,
    pub offset: i32,
    pub focus: Focus,
    pub edit: Edit,
    pub high: u16,
    pub keyboard: A,
    pub icons: HashMap<String, (u32, usize)>,
    pub last_hover: A,
    pub anim_start: u64,
    pub nav_start: u64,
    pub motion: bool,
    pub ticking: bool,
    pub cut_seq: u32,
    pub cut: Vec<PathBuf>,
    pub test: Option<Bench>,
    pub start: Instant,
    pub active: bool,
    pub last_ms: f64,
    pub load_start: Instant,
    pub loaded: bool,
    pub wheel: i32,
}
impl App {
    pub fn new(
        h: H,
        r: Rect,
        k: f32,
        input: Option<PathBuf>,
        test: Option<Bench>,
        start: Instant,
    ) -> Self {
        let readers = Readers::new(h);
        let isolated = test.is_some() || cfg!(feature = "qa") || (cfg!(test) && h == 0);
        let prefs = if isolated {
            Prefs::default()
        } else {
            Prefs::load()
        };
        let mut a = Self {
            settings_tab: 0,
            rubber: None,
            external: vec![],
            pointer: (0, 0),
            caret_drag: false,
            hint: String::new(),
            last_item: None,
            testing: isolated,
            reveal: None,
            scroll_to: None,
            watcher: None,
            serial: 0,
            notify: false,
            background: false,
            integrated: false,
            registered: false,
            prefix: String::new(),
            typed: 0,
            changing: false,
            hotkey: !isolated && prefs.shortcut && crate::routes::shortcut(h, true),
            closed: vec![],
            frames: 0,
            initial: 0.,
            startup: 0.,
            h,
            w: 0,
            ht: 0,
            k,
            canvas: None,
            hits: vec![],
            geo: Default::default(),
            tabs: vec![Tab {
                path: input,
                grid: prefs.grid,
                ..Default::default()
            }],
            tab: 0,
            prefs,
            accent: accent(),
            places: vec![],
            disks: vec![],
            aside: 0,
            files: vec![],
            list: vec![],
            sel: Default::default(),
            cursor: 0,
            anchor: 0,
            preserve: vec![],
            readers,
            pending: None,
            count: 0,
            skipped: 0,
            error: String::new(),
            work: None,
            toast: String::new(),
            popup: None,
            modal: None,
            hover: A::None,
            pressed: A::None,
            origin: (0, 0),
            dragging: false,
            thumb_y: 0,
            offset: 0,
            focus: Focus::List,
            edit: Edit::default(),
            high: 0,
            keyboard: A::None,
            icons: HashMap::new(),
            last_hover: A::None,
            anim_start: 0,
            nav_start: 0,
            motion: motion(),
            ticking: false,
            cut_seq: 0,
            cut: vec![],
            test,
            start,
            active: true,
            last_ms: 0.,
            load_start: start,
            loaded: false,
            wheel: 0,
        };
        #[cfg(test)]
        if h == 0 {
            a.w = r.w();
            a.ht = r.h();
            return a;
        }
        a.desktop_theme();
        a.resize(r, k);
        places(a.readers.tx.clone(), h);
        a.reload(false);
        if a.test.is_some() {
            post(h, PULSE);
        }
        a
    }
    pub fn desktop_theme(&mut self) {
        let cfg = crate::THEME
            .get()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .unwrap_or_default();
        let value = |name: &str| cfg.lines().find_map(|s| s.strip_prefix(name));
        self.accent = accent();
        if value("FilesColor=") != Some("0") {
            if let Some(v) = value("accent=#").and_then(|x| u32::from_str_radix(x, 16).ok()) {
                self.accent = 0xff000000 | v;
            }
        }
        if !self.testing && value("FilesTheme=") == Some("1") {
            self.prefs.dark = value("Theme=") != Some("2");
        }
        match self.prefs.view[3] {
            1 => self.prefs.dark = false,
            2 => self.prefs.dark = true,
            _ => {}
        }
        self.accent = match self.prefs.view[4] {
            1 => 0xffc8a4fe,
            2 => 0xff61c7a6,
            3 => 0xffff9980,
            4 => 0xff76b6ff,
            _ => self.accent,
        };
        self.motion = motion() && value("Motion=") != Some("0") && self.prefs.view[5] == 0;
        self.redraw();
    }
    pub fn current(&self) -> &Tab {
        &self.tabs[self.tab]
    }
    pub fn cur(&mut self) -> &mut Tab {
        &mut self.tabs[self.tab]
    }
    pub fn path(&self) -> Option<PathBuf> {
        self.current().path.clone()
    }
    pub fn title(&self, p: &Path) -> String {
        self.places
            .iter()
            .chain(&self.disks)
            .find(|e| e.path == p)
            .map(|e| e.name.clone())
            .unwrap_or_else(|| display(p))
    }
    pub fn favorites(&self) -> Vec<Place> {
        self.prefs
            .favorites
            .iter()
            .map(|path| Place {
                path: path.clone(),
                name: display(path),
                icon: 0xe735,
                kind: 7,
                space: None,
            })
            .collect()
    }
    pub fn resize(&mut self, r: Rect, k: f32) {
        if r.w() < 1 || r.h() < 1 {
            return;
        }
        let k = k
            .min(r.w() as f32 / 500.)
            .min(r.h() as f32 / 340.)
            .max(0.15);
        let dims = (
            (r.w() as f32 / k).ceil() as i32,
            (r.h() as f32 / k).ceil() as i32,
        );
        if (self.w, self.ht, self.k) == (dims.0, dims.1, k) {
            return;
        }
        (self.w, self.ht) = dims;
        self.k = k;
        self.canvas = None;
        self.popup = None;
        self.redraw();
    }
    pub fn redraw(&self) {
        redraw(self.h, None);
    }
    pub fn damage(&self, r: Rect) {
        redraw(self.h, Some(r.pad(2).scale(self.k)));
    }
    pub fn toast(&mut self, s: &str) {
        self.toast = s.into();
        timer(self.h, 2, 2650);
        self.redraw();
    }
    pub fn persist(&mut self) {
        if self.testing {
            return;
        }
        if self.prefs.save().is_err() {
            self.toast("Настройки не удалось сохранить");
        } else {
            crate::routes::notify_windows(self.h, 0x8323);
        }
    }
    pub fn sync_preferences(&mut self) {
        if self.testing {
            return;
        }
        let updated = Prefs::load();
        if self.hotkey && !updated.shortcut {
            self.hotkey = crate::routes::shortcut(self.h, false);
        }
        let refresh = updated.hidden != self.prefs.hidden;
        self.prefs = updated;
        self.desktop_theme();
        if refresh && self.path().is_some() {
            self.notify = true;
            self.refresh_if_ready();
        }
        self.redraw();
    }
    pub fn animate(&mut self, nav: bool) {
        if !self.motion {
            return;
        }
        if nav {
            self.nav_start = now();
        } else {
            self.anim_start = now();
        }
        if !self.ticking {
            timer(self.h, 1, 15);
            self.ticking = true;
        }
    }
    pub fn tick(&mut self) {
        let t = now();
        let moving = self.nav_start != 0;
        let hover = self.anim_start != 0;
        if moving {
            self.damage(self.geo.body);
            if t.saturating_sub(self.nav_start) >= 145 {
                self.nav_start = 0;
            }
        }
        if hover {
            self.touch(&self.hover);
            self.touch(&self.last_hover);
            if t.saturating_sub(self.anim_start) >= 105 {
                self.anim_start = 0;
                self.last_hover = A::None;
            }
        }
        if self.nav_start == 0 && self.anim_start == 0 {
            timer(self.h, 1, 0);
            self.ticking = false;
        }
    }
    pub fn touch(&self, a: &A) {
        if *a != A::None && *a != A::Blank {
            for hit in &self.hits {
                if hit.a == *a {
                    self.damage(hit.r);
                }
            }
        }
    }
    pub fn settings(&mut self) {
        self.integrated = !self.testing && crate::associations::pending();
        self.registered = self.integrated && crate::associations::active();
        self.focus = Focus::List;
        self.popup = None;
        self.keyboard = A::None;
        self.modal = Some(Modal::Settings);
        self.redraw();
    }
    fn busy(&self) -> bool {
        self.work.is_some()
            || self.modal.is_some()
            || self.dragging
            || self.caret_drag
            || self.rubber.is_some()
            || self.popup.is_some()
            || self.pressed != A::None
    }
    pub fn refresh_if_ready(&mut self) {
        if self.notify && self.pending.is_none() && !self.busy() {
            self.notify = false;
            if let Some(path) = self.path() {
                self.load_start = Instant::now();
                let t = self.current();
                self.pending = Some(self.readers.submit(path, t.sort, t.desc, self.prefs.hidden));
                self.background = true;
            }
        }
    }
    pub fn reload(&mut self, keep: bool) {
        self.prefix.clear();
        self.last_item = None;
        self.hint.clear();
        timer(self.h, 6, 0);
        self.typed = 0;
        self.background = false;
        self.reveal = None;
        self.scroll_to = None;
        self.notify = false;
        timer(self.h, 4, 0);
        if !self.testing {
            crate::routes::title(self.h, self.current().path.as_deref());
            if self.watcher.as_ref().map(|v| &v.path) != self.current().path.as_ref() {
                self.serial = self.serial.wrapping_add(1);
                self.watcher = self.path().and_then(|p| {
                    crate::watch::start(p, self.readers.tx.clone(), self.h, self.serial)
                });
            }
        }
        self.load_start = Instant::now();
        self.loaded = false;
        self.readers.cancel();
        self.pending = None;
        self.count = 0;
        self.skipped = 0;
        self.error.clear();
        self.preserve = if keep && self.list.is_empty() {
            std::mem::take(&mut self.preserve)
        } else if keep {
            self.sel
                .iter()
                .filter_map(|i| self.entry(*i).map(|e| e.os.clone()))
                .collect()
        } else {
            vec![]
        };
        self.files = vec![];
        self.list = vec![];
        self.sel.clear();
        self.anchor = 0;
        self.cursor = 0;
        self.popup = None;
        self.hover = A::None;
        self.pressed = A::None;
        self.dragging = false;
        self.rubber = None;
        self.caret_drag = false;
        timer(self.h, 5, 0);
        self.focus = Focus::List;
        self.keyboard = A::None;
        if let Some(path) = self.path() {
            let t = self.current();
            self.pending = Some(self.readers.submit(path, t.sort, t.desc, self.prefs.hidden));
        } else {
            self.animate(true);
        }
        self.redraw();
    }
    fn names(&self) -> Vec<std::ffi::OsString> {
        if self.pending.is_some() && self.list.is_empty() {
            return self.preserve.clone();
        }
        self.sel
            .iter()
            .take(512)
            .filter_map(|&i| self.entry(i).map(|f| f.os.clone()))
            .collect()
    }
    pub fn stash(&mut self) {
        self.cur().saved = self.names();
    }
    pub fn load_tab(&mut self) {
        let save = std::mem::take(&mut self.cur().saved);
        self.reload(false);
        self.preserve = save;
    }
    fn visit(&self) -> Visit {
        Visit {
            path: self.path(),
            scroll: self.current().scroll,
            query: self.current().query.clone(),
            saved: self.names(),
        }
    }
    pub fn go(&mut self, p: Option<PathBuf>) {
        if self.current().path == p && self.current().query.is_empty() {
            self.reload(true);
            return;
        }
        let history = self.visit();
        let t = self.cur();
        if t.back.len() >= 80 {
            t.back.remove(0);
        }
        t.back.push(history);
        t.next.clear();
        t.path = p;
        t.query.clear();
        t.scroll = 0;
        self.reload(false);
    }
    pub fn history(&mut self, back: bool) {
        let next = if back {
            self.cur().back.pop()
        } else {
            self.cur().next.pop()
        };
        if let Some(v) = next {
            let old = self.visit();
            let t = self.cur();
            if back {
                t.next.push(old);
            } else {
                t.back.push(old);
            }
            t.path = v.path;
            t.query = v.query;
            t.scroll = v.scroll;
            t.saved = v.saved;
            self.load_tab();
        }
    }
    pub fn reorder(&mut self, sort: Sort) {
        let tab = self.cur();
        tab.desc = if tab.sort == sort {
            !tab.desc
        } else {
            sort == Sort::Date
        };
        tab.sort = sort;
        let desc = tab.desc;
        if self.pending.is_some() && !self.background {
            self.reload(true);
            return;
        }
        if self.background {
            self.readers.cancel();
            self.pending = None;
            self.background = false;
            self.notify = true;
        }
        self.preserve = self
            .sel
            .iter()
            .filter_map(|&i| self.entry(i).map(|f| f.os.clone()))
            .collect();
        order(&mut self.files, sort, desc);
        self.cur().scroll = 0;
        self.filter();
        self.scroll_to = self.sel.first().copied();
    }
    pub fn new_tab(&mut self, p: Option<PathBuf>) {
        if self.tabs.len() >= 24 {
            self.toast("Открыто 24 вкладки");
            return;
        }
        self.stash();
        self.tab = self.tabs.len();
        self.tabs.push(Tab {
            path: p,
            grid: self.prefs.grid,
            ..Default::default()
        });
        self.reload(false);
    }
    pub fn entry(&self, i: usize) -> Option<&File> {
        self.files.get(*self.list.get(i)?)
    }
    pub fn file(&self, i: usize) -> Option<PathBuf> {
        Some(self.current().path.as_ref()?.join(&self.entry(i)?.os))
    }
    pub fn selected(&self) -> Vec<PathBuf> {
        self.sel.iter().filter_map(|i| self.file(*i)).collect()
    }
    pub fn filter(&mut self) {
        let q = self.current().query.trim().to_lowercase();
        self.list = (0..self.files.len())
            .filter(|&i| q.is_empty() || self.files[i].lower.contains(&q))
            .collect();
        self.sel.clear();
        self.anchor = 0;
        self.cursor = 0;
        if !self.preserve.is_empty() {
            let old: std::collections::HashSet<_> = self.preserve.drain(..).collect();
            self.sel = (0..self.list.len())
                .filter(|&i| old.contains(&self.files[self.list[i]].os))
                .collect();
            self.cursor = self.sel.first().copied().unwrap_or(0);
            self.anchor = self.cursor;
        }
        self.redraw();
    }
    pub fn shift_scroll(&mut self, y: i32) {
        let target = y.clamp(0, self.geo.max);
        if self.current().scroll != target {
            self.cur().scroll = target;
            self.hover = A::None;
            self.hint.clear();
            timer(self.h, 6, 0);
            self.damage(self.geo.body);
        }
    }
    pub fn select(&mut self, i: usize, ctrl: bool, shift: bool) {
        if i >= self.list.len() {
            return;
        }
        self.cursor = i;
        if !ctrl {
            self.sel.clear();
        }
        if shift {
            self.sel.extend(self.anchor.min(i)..=self.anchor.max(i));
        } else {
            self.anchor = i;
            if !self.sel.insert(i) {
                self.sel.remove(&i);
            }
        }
        self.redraw();
    }
    pub fn start_job(&mut self, job: Job, seq: u32) {
        if self.work.is_some() {
            self.toast("Дождитесь окончания текущей операции");
            return;
        }
        let status = Status::default();
        let phase = match &job {
            Job::Transfer(_, _, false) => 1,
            Job::Transfer(_, _, true) => 2,
            Job::Recycle(_) => 3,
            _ => 0,
        };
        if phase != 0 && !self.testing {
            timer(self.h, 8, 425);
        }
        self.work = Some(Active {
            phase,
            reveal: match &job {
                Job::Create(base, name) => Some(base.join(name)),
                Job::Rename(p, name) => Some(p.with_file_name(name)),
                _ => None,
            },
            state: status.clone(),
            label: job.label(),
            seq,
        });
        self.readers.operation(self.h, job, status);
        self.redraw();
    }
    pub fn can_close(&mut self) -> bool {
        if self.changing {
            self.toast("Сохраняем настройки папок…");
            return false;
        }
        if self.work.is_some() {
            self.toast("Дождитесь завершения или нажмите «Отмена»");
            false
        } else {
            true
        }
    }
    pub fn receive(&mut self) {
        while let Ok(reply) = self.readers.rx.try_recv() {
            match reply {
                Reply::Change(id) if id == self.serial => {
                    timer(self.h, 4, 220);
                    continue;
                }
                Reply::Integration(result) => {
                    self.changing = false;
                    self.settings();
                    if let Err(e) = result {
                        self.modal = Some(Modal::Error(e));
                    }
                }
                Reply::NewFile(result) => match result {
                    Ok(path) => {
                        if path.parent() == self.current().path.as_deref() {
                            self.cur().query.clear();
                            self.reload(false);
                            self.reveal = path.file_name().map(|v| v.to_owned());
                        }
                        self.toast("Файл создан");
                    }
                    Err(e) => {
                        self.modal = Some(Modal::Error(e));
                    }
                },
                Reply::Places(p) => self.places = p,
                Reply::Drive(d) => {
                    self.disks.retain(|v| v.path != d.path);
                    self.disks.push(d);
                    self.disks.sort_by(|a, b| a.path.cmp(&b.path));
                }
                Reply::Count(id, n) if Some(id) == self.pending => {
                    self.count = n;
                }
                Reply::Read(id, result)
                    if Some(id) == self.pending && id == self.readers.epoch.load(Relaxed) =>
                {
                    self.pending = None;
                    let silent = std::mem::take(&mut self.background);
                    if silent && self.busy() {
                        self.notify = true;
                        continue;
                    }
                    if silent {
                        self.preserve = self
                            .sel
                            .iter()
                            .filter_map(|i| self.entry(*i).map(|e| e.os.clone()))
                            .collect();
                        self.hover = A::None;
                    }
                    self.error.clear();
                    match result {
                        Ok(list) => {
                            self.skipped = list.unreadable;
                            self.files = list.files;
                            self.filter();
                            if let Some(name) = self.reveal.take() {
                                if let Some(i) =
                                    self.list.iter().position(|idx| self.files[*idx].os == name)
                                {
                                    self.select(i, false, false);
                                    self.scroll_to = Some(i);
                                } else {
                                    self.toast("Объект скрыт или перемещён");
                                }
                            }
                            if !silent {
                                self.animate(true);
                            }
                        }
                        Err(e) => {
                            self.files.clear();
                            self.list.clear();
                            self.sel.clear();
                            self.error = e;
                        }
                    }
                    self.last_ms = self.load_start.elapsed().as_secs_f64() * 1000.;
                    self.loaded = true;
                }
                Reply::OpenError => {
                    self.modal = Some(Modal::Error("Windows не удалось открыть файл".into()))
                }
                Reply::Complete(result) => {
                    timer(self.h, 8, 0);
                    let active = self.work.take();
                    if !self.testing && active.as_ref().is_some_and(|a| a.phase != 0) {
                        crate::routes::progress(self.h, 0, 0);
                    }
                    let seq = active.as_ref().map_or(0, |op| op.seq);
                    let target = active
                        .and_then(|op| op.reveal)
                        .filter(|p| result.is_ok() && p.parent() == self.current().path.as_deref());
                    if target.is_some() {
                        self.cur().query.clear();
                    }
                    self.reload(target.is_none());
                    self.reveal = target.and_then(|p| p.file_name().map(|s| s.to_owned()));
                    match result {
                        Ok(()) => {
                            clear_cut(self.h, seq);
                            if seq != 0 {
                                self.cut.clear();
                            }
                            self.toast("Готово");
                        }
                        Err(s) => {
                            if s == "Операция отменена" {
                                self.toast(&s);
                            } else {
                                self.modal = Some(Modal::Error(s));
                            }
                        }
                    }
                }
                _ => continue,
            }
            self.redraw();
        }
        if self.work.is_some() {
            self.damage(Rect::new(0, self.ht - 64, self.w, 64));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode() {
        let mut q = Edit::default();
        q.set("🦀ёж".into(), false);
        q.key(0, 8, false, false);
        q.add("ка");
        assert_eq!(q.text, "🦀ёка");
        q.key(0, 65, true, false);
        q.add("новое");
        assert_eq!(q.text, "новое");
    }
}
