//! Layout is expressed once in DIPs. Hit testing, keyboard navigation and drag
//! destinations all use these rectangles, including off-screen list rows.
use crate::{app::App, config::Config, paint::*, platform::*, startdata::*, view::*};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
const WIDTH: i32 = 660;
const HEIGHT: i32 = 660;
const LEFT: i32 = 36;
const CONTENT: i32 = 588;
const TOP: i32 = 151;
const BOTTOM: i32 = 565;
const ROOM: i32 = BOTTOM - TOP;
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Page {
    #[default]
    Home,
    All,
    More,
    Group(String),
    Index,
}
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Page(Page),
    Back,
    Mode(i32),
    Filter(u8),
    Jump(i32),
    Expand,
    Personal,
    Settings,
    Add,
    Pick(bool),
    Refresh,
    Pin(String),
    First(String),
    Out(String),
    Rename(String),
    Ungroup(String),
    SaveName,
    Hide(String),
    Reset,
    Admin(String),
    MoreSearch,
    Online,
    Session(u8, bool),
    Classic,
    ManageApps,
    Scroll,
}
fn op(a: Action) -> Act {
    Act::StartOp(a)
}

// Wheel deltas are expressed in 120ths of a detent. Keep the fractional
// remainder even when a precision touchpad sends a series of small packets.
#[derive(Default)]
pub struct Scroll {
    from: f64,
    target: f64,
    since: i64,
    last: i64,
    direction: i32,
    live: bool,
    sampled: Option<i64>,
}
impl Scroll {
    pub fn clear(&mut self) {
        *self = Self::default();
    }
    pub fn running(&self) -> bool {
        self.live
    }
    fn sample(&self, now: i64) -> f64 {
        let t = ((now - self.since) as f64 / 120.).clamp(0., 1.);
        self.target + (self.from - self.target) * (1. - t).powi(3)
    }
    pub fn wheel(
        &mut self,
        delta: i32,
        line: i32,
        pos: i32,
        max: i32,
        now: i64,
        animate: bool,
    ) -> i32 {
        if delta == 0 {
            return pos;
        }
        let reverse = self.direction != delta.signum();
        let continuous = self.direction != 0 && !reverse && now - self.last <= 250;
        let old = if self.live && !reverse {
            self.sample(now)
        } else {
            pos as f64
        };
        let dest = if continuous { self.target } else { pos as f64 };
        self.direction = delta.signum();
        self.last = now;
        self.from = old;
        self.target = (dest + delta as f64 * line as f64 / 120.).clamp(0., max as f64);
        self.since = now;
        self.live = animate && self.target.round() as i32 != pos;
        if self.live {
            // The hit map and the displayed offset move together on a frame.
            // A fast touchpad may submit many packets between two frames.
            pos
        } else {
            self.sampled = None;
            self.target.round() as i32
        }
    }
    pub fn due(&self, now: i64, animate: bool) -> bool {
        self.live && (!animate || self.sampled.is_none_or(|t| now - t >= 12))
    }
    pub fn advance(&mut self, now: i64, max: i32, animate: bool) -> i32 {
        self.sampled = Some(now);
        self.target = self.target.min(max as f64);
        let pos = if animate {
            self.sample(now)
        } else {
            self.target
        };
        let value = (pos.round() as i32).clamp(0, max);
        if value == self.target.round() as i32 || now - self.since >= 120 {
            self.live = false;
            self.sampled = None;
        }
        value
    }
}
pub fn scrollbar(max: i32, pos: i32) -> (i32, i32) {
    let size = (ROOM * ROOM / (max + ROOM)).max(25);
    let y = TOP + ((pos as i64) * (ROOM - size) as i64 / max.max(1) as i64) as i32;
    (y, size)
}
pub fn drag_anchor(max: i32, pos: i32, y: i32) -> i32 {
    let (top, h) = scrollbar(max, pos);
    if y >= top && y < top + h {
        y - top
    } else {
        h / 2
    }
}
pub fn drag_offset(max: i32, anchor: i32, y: i32) -> i32 {
    let (_, h) = scrollbar(max, 0);
    let span = (ROOM - h).max(1) as i64;
    (((y - TOP - anchor) as i64 * max as i64 + span / 2) / span).clamp(0, max as i64) as i32
}
#[cfg(test)]
mod scrolling {
    use super::*;
    #[test]
    fn burst_preserves_input_without_a_redraw_for_each_packet() {
        let mut w = Scroll::default();
        let (mut pos, mut frames) = (0, 0);
        for t in 0..240 {
            pos = w.wheel(1, 103, pos, 2048, t, true);
            if w.due(t, true) {
                frames += 1;
                pos = w.advance(t, 2048, true);
            }
        }
        assert_eq!(frames, 20);
        assert_eq!(w.advance(370, 2048, true), 206);
        assert!(!w.due(390, true));
        assert_eq!(w.wheel(-120, 103, 206, 2048, 400, false), 103);
    }
    #[test]
    fn touchpad_and_direction() {
        let mut s = Scroll::default();
        let mut y = 0;
        for t in 0..12 {
            y = s.wheel(10, 103, y, 1600, t * 5, true);
        }
        for t in 4..=11 {
            let n = s.advance(t * 16, 1600, true);
            assert!(n >= y && n <= 103);
            y = n;
        }
        assert_eq!(y, 103);
        assert!(!s.running());
        s.wheel(240, 103, y, 1600, 200, true);
        y = s.advance(230, 1600, true);
        assert!(y > 103 && y < 309);
        assert_eq!(s.wheel(-120, 103, y, 1600, 231, true), y);
        assert!(s.advance(245, 1600, true) < y);
        assert_eq!(s.advance(351, 1600, true), y - 103);
    }
    #[test]
    fn no_animation_and_borders() {
        let mut s = Scroll::default();
        let mut y = 0;
        for t in 0..12 {
            y = s.wheel(10, 103, y, 1600, t * 5, false);
        }
        assert_eq!(y, 103);
        assert_eq!(s.wheel(240, 103, y, 1600, 80, false), 309);
        assert_eq!(s.wheel(-1200, 103, 309, 1600, 90, false), 0);
        assert!(!s.running());
        let (top, h) = scrollbar(3000, 0);
        let grab = drag_anchor(3000, 0, top + 7);
        assert_eq!(drag_offset(3000, grab, top + 7), 0);
        assert_eq!(drag_offset(3000, grab, BOTTOM - h + 7), 3000);
    }
}
#[derive(Default)]
pub struct State {
    pub wheel: Scroll,
    layout: Option<Layout>,
    pub book: Book,
    pub page: Page,
    pub tab: u8,
    pub files: Vec<String>,
    pub docs: Vec<String>,
    pub nav: Vec<Node>,
    pub keyboard: bool,
    pub editing: Option<(String, String)>,
    pub selected_text: bool,
    pub drop_hint: Option<(String, bool, bool)>,
    pub pick: bool,
    pub last_shown: i64,
    pub last_native: i64,
    pub last_list: i64,
    pub last_recent: i64,
    pub previous: H,
    pub menu_start: bool,
    pub menu_key: Option<usize>,
    pub retry_focus: bool,
}
impl State {
    pub fn invalidate_layout(&mut self) {
        self.layout = None;
    }
    pub fn new(cfg: &Config) -> Self {
        let mut s = Self {
            book: Book::load(cfg),
            ..Default::default()
        };
        s.reset(cfg);
        s
    }
    pub fn reset(&mut self, c: &Config) {
        self.invalidate_layout();
        self.wheel.clear();
        self.page = if c.on("StartHome") {
            Page::All
        } else {
            Page::Home
        };
        self.tab = 0;
        self.keyboard = false;
        self.drop_hint = None;
        self.editing = None;
        self.selected_text = false;
        self.nav.clear();
        self.files.clear();
        if !c.on("StartRecent") {
            self.docs.clear();
        }
    }
}
#[derive(Clone)]
pub struct Node {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub a: Act,
    name: String,
    note: String,
    icon: u32,
    tile: bool,
}
impl Node {
    fn new(a: Act, x: i32, y: i32, w: i32, h: i32, name: &str, note: &str, icon: u32) -> Self {
        Self {
            a,
            x,
            y,
            w,
            h,
            name: name.into(),
            note: note.into(),
            icon,
            tile: false,
        }
    }
    fn title(y: i32, s: &str) -> Self {
        Self::new(Act::None, LEFT + 8, y, CONTENT - 16, 36, s, "", 0)
    }
}
#[derive(Default)]
struct Layout {
    items: Vec<Node>,
    y: i32,
    keyboard_index: Vec<usize>,
    key: Option<(Page, i32, i32, bool, String, u8)>,
}
impl Layout {
    fn heading(&mut self, label: &str) {
        self.items.push(Node::title(self.y, label));
        self.y += 38;
    }
    fn row(&mut self, a: Act, s: &str, note: &str, icon: u32) {
        let h = if note.is_empty() { 48 } else { 58 };
        self.items
            .push(Node::new(a, LEFT, self.y, CONTENT, h, s, note, icon));
        self.y += h;
    }
    fn grid(&mut self, ui: &Ui, ids: &[String], cols: i32) {
        let pitch = CONTENT / cols;
        let step = if ui.startup.page == Page::All && ui.cfg.p("StartView") == 0 {
            if ui.cfg.on("Labels") {
                103
            } else {
                82
            }
        } else if ui.cfg.on("Labels") {
            92
        } else {
            78
        };
        for (j, id) in ids.iter().enumerate() {
            let mut n = Node::new(
                Act::Launch(id.clone()),
                LEFT + (j as i32 % cols) * pitch,
                self.y + (j as i32 / cols) * step,
                pitch,
                step,
                &ui.start_name(id),
                "",
                0,
            );
            n.tile = true;
            self.items.push(n);
        }
        self.y += (ids.len() as i32 + cols - 1) / cols * step;
    }
}
fn first_letter(s: &str) -> char {
    s.chars()
        .find(|v| v.is_alphanumeric())
        .and_then(|c| c.to_uppercase().next())
        .filter(|c| c.is_alphabetic())
        .unwrap_or('#')
}
fn colors(t: Palette, hot: bool) -> (C, C) {
    if hot {
        (t.ac, t.ink)
    } else {
        (t.mid, t.text)
    }
}
fn label_icon(id: &str) -> u32 {
    if id.starts_with("web|") {
        0xe774
    } else if id.starts_with("dir|") {
        0xe8b7
    } else {
        match id.rsplit('.').next().unwrap_or("").to_lowercase().as_str() {
            "jpg" | "jpeg" | "png" | "gif" | "heic" | "webp" => 0xe91b,
            "mp3" | "wav" | "flac" => 0xe8d6,
            "mp4" | "mkv" | "avi" => 0xe714,
            "zip" | "rar" | "7z" => 0xe7b8,
            "pdf" => 0xea90,
            _ => 0xe8a5,
        }
    }
}
impl Ui {
    pub fn start_name(&self, id: &str) -> String {
        if let Some(g) = self.startup.book.groups.get(id) {
            return g.name.clone();
        }
        if resource(id) {
            return name(id);
        }
        self.apps
            .entries
            .get(id)
            .map(|e| e.name.clone())
            .unwrap_or_else(|| name(id))
    }
    pub fn start_bubble(&mut self, f: &mut Frame, t: Palette, id: &str, x: i32, y: i32, d: i32) {
        if let Some(g) = self.startup.book.groups.get(id) {
            let list = g
                .ids
                .iter()
                .filter(|v| !self.apps.system(v))
                .take(4)
                .cloned()
                .collect::<Vec<_>>();
            f.c.card(x - d / 2, y - d / 2, d, d, d / 3, mix(t.mid, t.ac, 0.33));
            for (j, k) in list.iter().enumerate() {
                if self.startup.book.groups.contains_key(k) {
                    continue;
                }
                self.start_bubble(
                    f,
                    t,
                    k,
                    x + if j % 2 == 0 { -d / 5 } else { d / 5 },
                    y + if j < 2 { -d / 5 } else { d / 5 },
                    (d * 36 / 100).max(8),
                );
            }
        } else if resource(id) {
            f.c.circle(
                x as f32,
                y as f32,
                d as f32 / 2.,
                if id.starts_with("dir|") {
                    t.ac
                } else {
                    t.circles[2]
                },
            );
            f.c.glyph(label_icon(id), x, y, d * 54 / 100, t.ink);
        } else {
            self.apps.ensure(id);
            self.apps
                .bubble(&mut f.c, t, id, x, y, d, self.cfg.p("Style"));
        }
    }
    fn suggestions(&self) -> Vec<(String, String)> {
        let b = &self.startup.book;
        let mut list = Vec::new();
        let mut add = |id: &String, label: &str| {
            if !self.apps.system(id)
                && !b.hidden.contains(id)
                && !list.iter().any(|v: &(String, String)| v.0 == *id)
            {
                list.push((id.clone(), label.to_string()));
            }
        };
        if self.cfg.on("StartNew") {
            for id in b
                .added
                .iter()
                .filter(|v| self.apps.catalog.contains(v))
                .take(3)
            {
                add(id, "Недавно добавлено");
            }
        }
        let mut freq = b.launches.clone();
        freq.sort_by_key(|v| std::cmp::Reverse(v.1));
        if self.cfg.on("StartHistory") {
            for (id, _) in freq
                .iter()
                .filter(|(v, _)| self.apps.catalog.contains(v))
                .take(2)
            {
                add(id, "Часто открываете");
            }
        }
        if self.cfg.on("StartRecent") {
            for id in &self.startup.docs {
                add(id, "Недавний файл");
            }
        }
        if self.cfg.on("StartHistory") {
            for (id, _) in &b.launches {
                if self.apps.catalog.contains(id) {
                    add(id, "Из недавних");
                }
            }
        }
        if list.len() < 4 {
            for (label, path) in &self.hub.places {
                let id = format!("dir|{}", path.display());
                if !b.hidden.contains(&id) && !list.iter().any(|(i, _)| i == &id) {
                    list.push((id, label.clone()));
                }
                if list.len() >= 4 {
                    break;
                }
            }
        }
        list
    }
    fn search_layout(&self) -> Layout {
        let mut l = Layout::default();
        let tab = self.startup.tab;
        let q = self.query.trim().to_lowercase();
        let show = |n| tab == 0 || tab == n;
        let mut files = vec![];
        for id in self
            .startup
            .files
            .iter()
            .chain(self.startup.docs.iter())
            .chain(self.startup.book.pins.iter())
        {
            if resource(id) && name(id).to_lowercase().contains(&q) && !files.contains(id) {
                files.push(id.clone());
            }
        }
        for (label, path) in &self.hub.places {
            let id = format!("dir|{}", path.display());
            if label.to_lowercase().contains(&q) && !files.contains(&id) {
                files.push(id);
            }
        }
        if show(1) && !self.matches.is_empty() {
            l.heading("Приложения");
            for id in self
                .matches
                .iter()
                .take(if tab == 0 { 4 } else { usize::MAX })
            {
                l.row(Act::Launch(id.clone()), &self.start_name(id), "", 0);
            }
            if tab == 0 && self.matches.len() > 4 {
                l.row(
                    op(Action::Filter(1)),
                    &format!("Все приложения  ·  {}", self.matches.len()),
                    "",
                    0xe76c,
                );
            }
        }
        if show(3) {
            let mut found = false;
            for &(title, uri, keywords, icon) in SETTINGS {
                if title.to_lowercase().contains(&q) || keywords.contains(&q) {
                    if !found {
                        l.heading("Параметры Windows");
                        found = true;
                    }
                    l.row(Act::Uri(uri), title, "", icon);
                }
            }
            if ["pixel", "пуск", "настройки", "док", "шторка"]
                .iter()
                .any(|v| v.contains(&q))
            {
                l.row(op(Action::Settings), "Настройки Pixel Launcher", "", 0xe713);
            }
        }
        for (n, title) in [(2, "Файлы"), (4, "Папки")] {
            if !show(n) {
                continue;
            }
            let set = files
                .iter()
                .filter(|v| v.starts_with(if n == 4 { "dir|" } else { "doc|" }))
                .collect::<Vec<_>>();
            if !set.is_empty() {
                l.heading(title);
            }
            for id in set.into_iter().take(if tab == 0 { 5 } else { usize::MAX }) {
                let note = Path::new(&id[4..])
                    .parent()
                    .map(|v| v.to_string_lossy().into_owned())
                    .unwrap_or_default();
                l.row(Act::Launch(id.clone()), &name(id), &note, label_icon(id));
            }
        }
        if tab == 0 && web(&self.query) {
            l.row(
                Act::Launch(format!("web|{}", self.query)),
                &self.query,
                "Открыть в браузере",
                0xe774,
            );
        }
        if l.items.is_empty() {
            l.heading("Совпадений нет");
        }
        if matches!(tab, 0 | 2 | 4) {
            l.row(
                op(Action::MoreSearch),
                "Поиск по компьютеру",
                "Открыть поиск Windows",
                0xe721,
            );
        }
        if tab == 0 {
            l.row(
                op(Action::Online),
                "Искать в интернете",
                "Передать запрос в Bing через браузер",
                0xe774,
            );
        }
        l
    }
    fn start_layout(&self) -> Layout {
        if !self.query.trim().is_empty() {
            return self.search_layout();
        }
        let s = &self.startup;
        let p = &self.cfg;
        let cols = p.p("Columns");
        let mut l = Layout::default();
        match &s.page {
            Page::Home | Page::More => {
                if s.page == Page::Home {
                    let items: Vec<_> = s
                        .book
                        .pins
                        .iter()
                        .filter(|id| !self.apps.system(id))
                        .cloned()
                        .collect();
                    let n = if p.on("StartExpand") {
                        items.len()
                    } else {
                        items.len().min(cols as usize * 2)
                    };
                    l.grid(self, &items[..n], cols);
                    if items.is_empty() {
                        l.row(
                            op(Action::Page(Page::All)),
                            "Закрепите первое приложение",
                            "Правой кнопкой по приложению → В «Пуск»",
                            0xe718,
                        );
                    }
                    if items.len() > cols as usize * 2 {
                        l.row(
                            op(Action::Expand),
                            if n < items.len() {
                                "Показать все закрепления"
                            } else {
                                "Свернуть закрепления"
                            },
                            "",
                            if n < items.len() { 0xe70d } else { 0xe70e },
                        );
                    }
                }
                if p.on("StartTips") || s.page == Page::More {
                    let rec = self.suggestions();
                    if s.page == Page::Home && !rec.is_empty() {
                        l.y += 8;
                        l.heading(if rec.iter().all(|(id, _)| id.starts_with("dir|")) {
                            "Быстрый доступ"
                        } else {
                            "Рекомендуем"
                        });
                        if rec.len() > 4 {
                            l.items.push(Node::new(
                                op(Action::Page(Page::More)),
                                LEFT + CONTENT - 95,
                                l.y - 38,
                                90,
                                32,
                                "Ещё  ›",
                                "",
                                0,
                            ));
                        }
                    }
                    for (i, (id, note)) in rec
                        .iter()
                        .take(if s.page == Page::Home { 4 } else { 48 })
                        .enumerate()
                    {
                        let (title, note) = if id.starts_with("dir|") {
                            (note.clone(), "Папка")
                        } else {
                            (self.start_name(id), note.as_str())
                        };
                        l.items.push(Node::new(
                            Act::Launch(id.clone()),
                            LEFT + i as i32 % 2 * 296,
                            l.y,
                            292,
                            67,
                            &title,
                            note,
                            0,
                        ));
                        if i % 2 == 1 || i + 1 == rec.len() {
                            l.y += 67;
                        }
                    }
                }
                if s.page == Page::Home && p.on("StartPreview") {
                    let ids = self
                        .matches
                        .iter()
                        .filter(|id| !s.book.pinned(id))
                        .cloned()
                        .collect::<Vec<_>>();
                    if !ids.is_empty() {
                        l.y += 6;
                        l.heading("Приложения");
                        l.grid(self, &ids, cols);
                    }
                }
            }
            Page::Group(id) => {
                if let Some(g) = s.book.groups.get(id) {
                    let ids = g
                        .ids
                        .iter()
                        .filter(|v| !self.apps.system(v))
                        .cloned()
                        .collect::<Vec<_>>();
                    l.grid(self, &ids, cols);
                }
            }
            Page::Index | Page::All => {
                if self.matches.is_empty() {
                    l.heading("Загрузка приложений…");
                }
                if p.p("StartView") == 0 && s.page == Page::All {
                    l.grid(self, &self.matches, cols);
                } else {
                    let mut groups = BTreeMap::<String, Vec<String>>::new();
                    for id in &self.matches {
                        let name = self.start_name(id);
                        let heading = if p.p("StartView") == 2 {
                            category(&name).to_owned()
                        } else if p.on("PinnedFirst") && s.book.pinned(id) {
                            "Закреплено".into()
                        } else {
                            first_letter(&name).to_string()
                        };
                        groups.entry(heading).or_default().push(id.clone());
                    }
                    let mut index = Layout::default();
                    let mut sorted = groups.iter().collect::<Vec<_>>();
                    sorted.sort_by_key(|(k, _)| match k.as_str() {
                        "Закреплено" => 0,
                        "Другие приложения" => 2,
                        _ => 1,
                    });
                    for (i, (k, v)) in sorted.into_iter().enumerate() {
                        let (col, row) = (i as i32 % 7, i as i32 / 7);
                        index.items.push(Node::new(
                            op(Action::Jump(l.y)),
                            LEFT + col * 84,
                            row * 57,
                            81,
                            54,
                            k,
                            "",
                            0,
                        ));
                        index.y = (row + 1) * 57;
                        if p.p("StartView") == 2 {
                            l.heading(k);
                            l.grid(self, v, cols);
                            l.y += 5;
                        } else {
                            l.items.push(Node::new(
                                op(Action::Page(Page::Index)),
                                LEFT,
                                l.y,
                                CONTENT,
                                38,
                                k,
                                "",
                                0,
                            ));
                            l.y += 38;
                            for id in v {
                                l.row(Act::Launch(id.clone()), &self.start_name(id), "", 0);
                            }
                        }
                    }
                    if s.page == Page::Index {
                        return index;
                    }
                }
            }
        }
        l
    }
}
fn pill(f: &mut Frame, ui: &Ui, t: Palette, x: i32, y: i32, w: i32, s: &str, a: Act, on: bool) {
    let (bg, fg) = colors(t, on);
    f.btn(
        x,
        y,
        w,
        36,
        18,
        if ui.hover == a && !on { t.chip } else { bg },
        fg,
        s,
        13,
        a,
    );
}
fn round(f: &mut Frame, ui: &Ui, t: Palette, x: i32, y: i32, icon: u32, a: Act, tip: &str) {
    f.sym(
        x,
        y,
        40,
        if ui.hover == a { t.chip } else { 0 },
        t.text,
        icon,
        18,
        a,
    );
    f.hint(tip);
}
#[derive(PartialEq)]
struct ChromeKey {
    scale: u32,
    corner: i32,
    shadow: bool,
    accent: u32,
    theme: i32,
    page: Page,
    group: String,
    query: String,
    tab: u8,
    editing: Option<(String, String)>,
    selected: bool,
    hot: Act,
    view: i32,
    places: i32,
}
impl ChromeKey {
    fn same_surface(&self, other: &Self) -> bool {
        self.scale == other.scale
            && self.corner == other.corner
            && self.shadow == other.shadow
            && self.accent == other.accent
            && self.theme == other.theme
    }
}
pub struct Chrome {
    key: ChromeKey,
    fixed: usize,
}
impl Ui {
    pub fn start(&mut self) -> Frame {
        self.start_with(None)
    }
    pub fn start_with(&mut self, old: Option<Frame>) -> Frame {
        let area = self.area();
        let (_, _, _, _, dx, dy) = self.dock_dims();
        let k = (self.zoom() * self.cfg.p("StartSize") as f32 / 100.)
            .min(area.w() as f32 / WIDTH as f32)
            .min((dy - self.top() + 12) as f32 / HEIGHT as f32)
            .max(0.15);
        let x = if self.cfg.on("AlignStart") {
            dx.min(area.r - sc(WIDTH, k)).max(area.l)
        } else {
            area.l + (area.w() - sc(WIDTH, k)) / 2
        };
        let y = dy - sc(HEIGHT - 12, k);
        let t = Palette::new(&self.cfg);
        let r = self.cfg.p("Corner").clamp(15, 34);
        let page = self.startup.page.clone();
        let hot = match &self.hover {
            Act::Launch(_)
            | Act::StartOp(
                Action::Scroll | Action::Jump(_) | Action::Page(Page::Index | Page::More),
            ) => Act::None,
            v => v.clone(),
        };
        let key = ChromeKey {
            scale: k.to_bits(),
            corner: r,
            shadow: t.shadow,
            accent: self.cfg.accent,
            theme: self.cfg.p("Theme"),
            page: page.clone(),
            group: if let Page::Group(id) = &page {
                self.start_name(id)
            } else {
                String::new()
            },
            query: self.query.clone(),
            tab: self.startup.tab,
            editing: self.startup.editing.clone(),
            selected: self.startup.selected_text,
            hot,
            view: self.cfg.p("StartView"),
            places: PLACES
                .iter()
                .fold(0, |m, (_, name, _)| m * 2 + self.cfg.p(name)),
        };
        let mut f = if let Some(mut prev) = old.filter(|f| {
            f.start_chrome
                .as_ref()
                .is_some_and(|c| c.key.same_surface(&key))
        }) {
            prev.x = x;
            prev.y = y;
            let chrome = prev.start_chrome.as_ref().unwrap();
            if chrome.key == key {
                prev.hits.truncate(chrome.fixed);
                prev.c.clear_band(32, 147, 638, 569, t.bg);
            } else {
                prev.hits.clear();
                prev.start_chrome = None;
                prev.c.clear_band(31, 34, 638, 630, t.bg);
                // At rounded corners the interior must not spill into the shadow.
                prev.c.clear_band(36, 630, 621, 634, t.bg);
            }
            prev
        } else {
            let prev = Frame::new(x, y, WIDTH, HEIGHT, k);
            if t.shadow {
                prev.c.shadow(16, 16, 628, 628, r);
            }
            prev.c.card(16, 16, 628, 628, r, t.bg);
            prev
        };
        if f.start_chrome.is_none() {
            let editing = self.startup.editing.as_ref();
            let query = editing.map_or(self.query.as_str(), |v| v.1.as_str());
            let empty = query.is_empty();
            let search = !self.query.trim().is_empty();
            f.c.card(36, 35, 536, 52, 26, t.tile);
            f.c.glyph(
                if editing.is_some() { 0xe70f } else { 0xe721 },
                64,
                61,
                19,
                t.ac,
            );
            if self.startup.selected_text && !empty {
                f.c.card(87, 46, 430, 30, 8, t.chip);
            }
            f.c.text(
                if empty {
                    if editing.is_some() {
                        "Название папки"
                    } else {
                        "Поиск приложений, файлов и параметров"
                    }
                } else {
                    query
                },
                91,
                35,
                429,
                52,
                16,
                if empty { t.faint } else { t.text },
                0,
                0,
            );
            f.hit(36, 35, 485, 52, Act::Field(3));
            if editing.is_some() {
                round(
                    &mut f,
                    self,
                    t,
                    524,
                    41,
                    0xe73e,
                    op(Action::SaveName),
                    "Сохранить",
                );
            } else if search {
                round(&mut f, self, t, 524, 41, 0xe711, Act::Clear, "Очистить");
            }
            f.sym(
                580,
                39,
                44,
                if self.hover == op(Action::Settings) {
                    t.chip
                } else {
                    t.mid
                },
                t.ac,
                0xe713,
                20,
                op(Action::Settings),
            );
            f.hint("Настройки «Пуска»");
            if search {
                let mut x = 36;
                for (i, (title, w)) in [
                    ("Всё", 66),
                    ("Приложения", 140),
                    ("Файлы", 108),
                    ("Параметры", 137),
                    ("Папки", 105),
                ]
                .into_iter()
                .enumerate()
                {
                    pill(
                        &mut f,
                        self,
                        t,
                        x,
                        103,
                        w,
                        title,
                        op(Action::Filter(i as u8)),
                        self.startup.tab == i as u8,
                    );
                    x += w + 8;
                }
            } else if page == Page::Home {
                f.c.text("Закреплено", 44, 98, 290, 45, 19, t.text, 1, 0);
                round(
                    &mut f,
                    self,
                    t,
                    394,
                    101,
                    0xe710,
                    op(Action::Add),
                    "Добавить в «Пуск»",
                );
                pill(
                    &mut f,
                    self,
                    t,
                    440,
                    103,
                    184,
                    "Все приложения   ›",
                    op(Action::Page(Page::All)),
                    false,
                );
            } else {
                round(&mut f, self, t, 35, 101, 0xe72b, op(Action::Back), "Назад");
                let title = match &page {
                    Page::All => "Все приложения".into(),
                    Page::Index => "Перейти к букве".into(),
                    Page::More => "Рекомендуем".into(),
                    Page::Group(k) => self.start_name(k),
                    _ => String::new(),
                };
                f.c.text(
                    &title,
                    85,
                    99,
                    if page == Page::All { 198 } else { 455 },
                    44,
                    18,
                    t.text,
                    1,
                    0,
                );
                if page == Page::All {
                    let mut x = 294;
                    for (i, (s, w)) in [("Сетка", 77), ("Список", 82), ("Категории", 109)]
                        .into_iter()
                        .enumerate()
                    {
                        pill(
                            &mut f,
                            self,
                            t,
                            x,
                            103,
                            w,
                            s,
                            op(Action::Mode(i as i32)),
                            self.cfg.p("StartView") == i as i32,
                        );
                        x += w + 4;
                    }
                    round(
                        &mut f,
                        self,
                        t,
                        584,
                        101,
                        0xe72c,
                        op(Action::Refresh),
                        "Обновить список",
                    );
                } else if let Page::Group(k) = &page {
                    round(
                        &mut f,
                        self,
                        t,
                        576,
                        101,
                        0xe70f,
                        op(Action::Rename(k.clone())),
                        "Переименовать папку",
                    );
                } else if page == Page::More {
                    pill(
                        &mut f,
                        self,
                        t,
                        476,
                        103,
                        146,
                        "Очистить",
                        op(Action::Reset),
                        false,
                    );
                }
            }
            f.c.card(34, 576, 592, 1, 0, mix(t.bg, t.faint, 0.15));
            let user = std::env::var("USERNAME").unwrap_or_else(|_| "Профиль".into());
            let initial = user
                .chars()
                .next()
                .unwrap_or('П')
                .to_uppercase()
                .to_string();
            if self.hover == op(Action::Personal) {
                f.c.card(36, 586, 202, 48, 24, t.mid);
            }
            f.c.circle(60., 610., 18., t.ac);
            f.c.text(&initial, 42, 592, 36, 36, 16, t.ink, 1, 1);
            f.c.text(&user, 88, 587, 140, 46, 15, t.text, 1, 0);
            f.hit(36, 586, 202, 48, op(Action::Personal));
            f.hint("Учётная запись");
            f.sym(
                578,
                588,
                44,
                if self.hover == Act::Power {
                    t.chip
                } else {
                    t.mid
                },
                t.ac,
                0xe7e8,
                20,
                Act::Power,
            );
            f.hint("Питание");
            round(
                &mut f,
                self,
                t,
                528,
                590,
                0xe770,
                Act::Uri(""),
                "Параметры Windows",
            );
            let mut right = 524;
            for (name, key, icon) in PLACES.into_iter().rev() {
                if !self.cfg.on(key) {
                    continue;
                }
                if let Some((_, path)) = self.hub.places.iter().find(|v| v.0 == name) {
                    right -= 43;
                    round(
                        &mut f,
                        self,
                        t,
                        right,
                        590,
                        icon,
                        Act::OpenPath(path.clone()),
                        name,
                    );
                }
            }
            f.start_chrome = Some(Box::new(Chrome {
                key,
                fixed: f.hits.len(),
            }));
        }
        // Layout is expressed in DIPs. A wheel, icon arrival, hover or monitor
        // change only affects rendering. Rebuild rows when the model changes.
        let key = (
            page.clone(),
            self.cfg.p("StartView"),
            self.cfg.p("Columns"),
            self.cfg.on("Labels"),
            self.query.clone(),
            self.startup.tab,
        );
        let layout = self
            .startup
            .layout
            .take()
            .filter(|l| l.key.as_ref() == Some(&key))
            .unwrap_or_else(|| {
                let mut l = self.start_layout();
                l.key = Some(key);
                self.startup.nav.clear();
                l.keyboard_index.reserve(l.items.len());
                for node in &l.items {
                    l.keyboard_index.push(self.startup.nav.len());
                    if node.a != Act::None {
                        self.startup.nav.push(node.clone());
                    }
                }
                debug_assert!(l.items.windows(2).all(|pair| pair[0].y <= pair[1].y));
                l
            });
        f.scroll = (layout.y - ROOM + 4).max(0);
        self.scroll[START] = self.scroll[START].clamp(0, f.scroll);
        let scroll = self.scroll[START];
        let saved = f.c.save();
        f.c.clip(LEFT - 2, TOP, CONTENT + 4, ROOM);
        f.clip = Some(Rect {
            l: LEFT - 2,
            t: TOP,
            r: LEFT + CONTENT + 2,
            b: BOTTOM,
        });
        // Include one row above/below for asynchronous icon prefetch. All
        // rows start in ascending y order, including multi-column headings.
        let first = layout.items.partition_point(|n| n.y < scroll - 220);
        for (idx, n) in layout.items.iter().enumerate().skip(first) {
            if n.y >= scroll + ROOM + 145 {
                break;
            }
            let (x, y, w, h) = (n.x, TOP + n.y - scroll, n.w, n.h);
            let index = layout.keyboard_index[idx];
            if y >= BOTTOM || y + h <= TOP {
                if y < BOTTOM + 145 && y + h > TOP - 100 {
                    if let Act::Launch(id) = &n.a {
                        let dim = if n.tile {
                            self.cfg.p("AppSize").min(w - 10)
                        } else {
                            39
                        };
                        let ratio = if self.cfg.p("Style") == 2 { 1.0 } else { 0.72 };
                        self.apps
                            .prefetch(id, (dim as f32 * k * ratio * 1.12).ceil() as i32);
                    }
                }
                continue;
            }
            if n.a == Act::None {
                f.c.text(&n.name, x, y, w - 95, h, 16, t.text, 1, 0);
                continue;
            }
            let hot = self.hover == n.a || self.startup.keyboard && index == self.selected;
            let press = self.pressed == n.a;
            let fill = if press {
                mix(t.bg, t.ac, 0.34)
            } else if hot {
                mix(t.bg, t.ac, 0.20)
            } else {
                0
            };
            if n.tile {
                let Act::Launch(ref id) = n.a else {
                    continue;
                };
                let labels = self.cfg.on("Labels");
                let cy = y + h / 2 - if labels { 11 } else { 0 };
                let dim = self.cfg.p("AppSize").min(w - 10);
                let d = sc(
                    dim,
                    if press {
                        0.94
                    } else if hot {
                        1.04
                    } else {
                        1.
                    },
                );
                let drop = self
                    .startup
                    .drop_hint
                    .clone()
                    .filter(|(target, _, _)| target == id);
                if let Some((_, true, _)) = drop {
                    f.c.card(x + 2, y + 1, w - 4, h - 2, 24, mix(t.bg, t.ac, 0.39));
                } else if fill != 0 {
                    f.c.card(x + 2, y + 1, w - 4, h - 2, 24, fill);
                }
                if let Some((_, false, after)) = drop {
                    f.c.card(
                        if after { x + w - 3 } else { x },
                        y + 10,
                        3,
                        h - 20,
                        1,
                        t.ac,
                    );
                }
                self.start_bubble(&mut f, t, id, x + w / 2, cy, d);
                if labels {
                    f.c.text(&n.name, x + 4, cy + 31, w - 8, 21, 13, t.text, 0, 1);
                }
                if page == Page::All && self.startup.book.pinned(id) {
                    let px = x + (w + d) / 2 - 13;
                    f.c.card(px, cy + 8, 18, 18, 9, t.ink);
                    f.c.glyph(0xe718, px + 9, cy + 17, 10, 0xffffffff);
                }
            } else if let Act::StartOp(
                Action::Page(Page::More) | Action::Jump(_) | Action::Page(Page::Index),
            ) = n.a
            {
                let jump = matches!(n.a, Act::StartOp(Action::Jump(_)));
                if jump || hot {
                    f.c.card(
                        x + 2,
                        y + 2,
                        w - 4,
                        h - 4,
                        16,
                        if hot { t.chip } else { t.mid },
                    );
                }
                f.c.text(
                    &n.name,
                    x + 8,
                    y,
                    w - 16,
                    h,
                    if jump { 18 } else { 15 },
                    t.ac,
                    1,
                    if w < 120 { 1 } else { 0 },
                );
            } else {
                if fill != 0 || n.note != "" {
                    f.c.card(
                        x + 1,
                        y + 2,
                        w - 2,
                        h - 4,
                        20,
                        if fill != 0 { fill } else { t.tile },
                    );
                }
                let cx = x + 29;
                let cy = y + h / 2;
                if let Act::Launch(ref id) = n.a {
                    self.start_bubble(
                        &mut f,
                        t,
                        id,
                        cx,
                        cy,
                        if n.note.is_empty() { 34 } else { 39 },
                    );
                } else {
                    f.c.glyph(n.icon, cx, cy, 20, t.ac);
                }
                let top = if n.note.is_empty() { cy - 12 } else { cy - 22 };
                f.c.text(&n.name, x + 59, top, w - 73, 24, 14, t.text, 1, 0);
                if !n.note.is_empty() {
                    f.c.text(&n.note, x + 59, cy + 1, w - 71, 20, 12, t.faint, 0, 0);
                }
            }
            f.hit(x, y, w, h, n.a.clone());
            f.hint(&n.name);
        }
        self.startup.layout = Some(layout);
        self.selected = self.selected.min(self.startup.nav.len().saturating_sub(1));
        f.c.restore(saved);
        f.clip = None;
        if f.scroll > 0 {
            let (y, size) = scrollbar(f.scroll, scroll);
            f.c.card(631, y, 4, size, 2, t.dim);
            f.hit(624, TOP, 17, ROOM, op(Action::Scroll));
        }

        f
    }
}
impl App {
    pub fn store_start(&mut self) {
        self.ui.startup.invalidate_layout();
        if self.ui.startup.book.persist().is_err() {
            self.toast("Не удалось сохранить меню «Пуск»");
        }
    }
    pub fn record_launch(&mut self, id: &str) {
        if self.ui.cfg.on("StartHistory") && !self.ui.apps.system(id) {
            self.ui.startup.book.touch(id);
            self.store_start();
        }
    }
    pub fn shortcut_settings(&mut self) {
        if self.qa {
            return;
        }
        if !self
            .shortcut
            .enable(self.hwnd[DOCK], self.ui.cfg.on("StartWin"))
        {
            self.toast("Клавиша Win недоступна. Используйте кнопку дока");
        }
    }
    pub fn start_options(&mut self, key: &str) {
        self.ui.startup.invalidate_layout();
        if matches!(key, "StartWin" | "all") {
            self.shortcut_settings();
        }
        if matches!(key, "StartHistory" | "StartNew" | "StartRecent" | "all") {
            if !self.ui.cfg.on("StartHistory") {
                self.ui.startup.book.launches.clear();
            }
            if !self.ui.cfg.on("StartNew") {
                self.ui.startup.book.catalog(&[], false);
            }
            if !self.ui.cfg.on("StartRecent") {
                self.ui.startup.docs.clear();
            }
            self.store_start();
        }
    }
    pub fn refresh_catalog(&mut self) {
        if self.qa {
            return;
        }
        if time() - self.ui.startup.last_list < 1500 {
            return;
        }
        self.ui.startup.last_list = time();
        let (tx, rx) = std::sync::mpsc::channel();
        self.apps = rx;
        std::thread::spawn(move || {
            let _ = tx.send(crate::catalog::enumerate());
        });
    }
    pub fn got_apps(&mut self) {
        self.ui.startup.last_list = time();
        let ids: Vec<_> = self
            .ui
            .apps
            .catalog
            .iter()
            .filter(|v| !self.ui.apps.system(v))
            .cloned()
            .collect();
        let b = &mut self.ui.startup.book;
        let initial = !crate::update::profile().join("Pixel.Start").exists();
        if initial {
            b.pins = self
                .ui
                .cfg
                .pins
                .iter()
                .filter(|v| !self.ui.apps.system(v))
                .cloned()
                .collect();
        }
        if b.catalog(&ids, self.ui.cfg.on("StartNew")) || initial {
            self.store_start();
        }
    }
    pub fn start_open(&mut self) {
        let now = time();
        let fg = foreground();
        if !self.hwnd.contains(&fg)
            && !info(pid(fg))
                .0
                .to_ascii_lowercase()
                .ends_with("\\startmenuexperiencehost.exe")
        {
            self.ui.startup.previous = fg;
        }
        self.ui.startup.reset(&self.ui.cfg);
        self.ui.startup.last_shown = now;
        self.ui.startup.retry_focus = true;
        if self.ui.startup.last_list != 0 && now - self.ui.startup.last_list > 60000 {
            self.refresh_catalog();
        }
        self.request_search();
    }
    pub fn request_search(&mut self) {
        self.ui.startup.invalidate_layout();
        let q = self.ui.query.trim().to_string();
        self.ui.startup.files.clear();
        if self.qa {
            return;
        }
        let folders = if self.ui.cfg.on("StartSearch") && q.chars().count() >= 2 {
            self.ui.hub.places.iter().map(|(_, p)| p.clone()).collect()
        } else {
            vec![]
        };
        let recent = self.ui.cfg.on("StartRecent")
            && self.ui.cfg.on("StartTips")
            && time() - self.ui.startup.last_recent > 20000;
        self.finder.submit(q, folders, recent);
    }
    pub fn poll_start(&mut self) {
        if let Some((files, docs)) = self.finder.ready() {
            if self.show[START] {
                self.ui.startup.invalidate_layout();
                self.ui.startup.files = files;
                if let Some(items) = docs {
                    self.ui.startup.docs = items;
                    self.ui.startup.last_recent = time();
                }
                self.dirty[START] = true;
            }
        }
    }
    pub fn win_start(&mut self, native: bool) {
        if self.qa || !self.ui.cfg.on("StartWin") || self.picker.is_some() {
            return;
        }
        let now = time();
        if native {
            if now - self.ui.startup.last_native < 360 {
                return;
            }
            self.ui.startup.last_native = now;
            if self.show[START] && now - self.ui.startup.last_shown < 500 {
                self.focus = Some(START);
                self.dirty[START] = true;
                return;
            }
        } else {
            self.ui.startup.last_native = now;
        }
        if self.show[START] {
            self.dismiss();
            let prev = self.ui.startup.previous;
            if prev != 0 && visible(prev) && !iconic(prev) {
                unsafe {
                    SetForegroundWindow(prev);
                }
            }
        } else {
            self.open(START, true);
        }
    }
    pub fn start_host(&mut self, h: H) {
        if self.qa
            || !self.ui.cfg.on("StartWin")
            || h == 0
            || self.hwnd.contains(&h)
            || foreground() != h
        {
            return;
        }
        if !matches!(
            class(h).as_str(),
            "Windows.UI.Core.CoreWindow"
                | "ApplicationFrameWindow"
                | "XamlExplorerHostIslandWindow"
                | "Windows.UI.Composition.DesktopWindowContentBridge"
        ) {
            return;
        }
        let path = info(pid(h)).0;
        if path
            .to_ascii_lowercase()
            .ends_with("\\startmenuexperiencehost.exe")
        {
            // Windows exposes no supported replacement handler for the Explorer
            // button. Take foreground only when the native Start host opens.
            self.win_start(true);
        }
    }
    pub fn start_drag(&self, p: Pt, id: &str) -> Option<(String, bool, bool)> {
        let dest = self.hit(START, p)?;
        let Act::Launch(to) = dest.a else { return None };
        let b = &self.ui.startup.book;
        if !self.ui.query.is_empty()
            || !matches!(self.ui.startup.page, Page::Home | Page::Group(_))
            || self.ui.apps.system(id)
            || !b.pinned(&to)
            || id == to
        {
            return None;
        }
        let x = self.frame[START].as_ref()?.local(p).0;
        let offset = 2 * x - dest.r.l - dest.r.r;
        let join = !b.groups.contains_key(id)
            && matches!(self.ui.startup.page, Page::Home)
            && offset.abs() * 2 < dest.r.w();
        Some((to, join, offset > 0))
    }
    pub fn start_reset(&mut self) {
        self.ui.startup.keyboard = false;
        self.ui.startup.selected_text = false;
        self.ui.startup.tab = 0;
        self.ui.startup.editing = None;
        self.ui.query.clear();
        self.ui.filter();
        self.request_search();
        self.dirty[START] = true;
        self.focus = Some(START);
    }
    pub fn start_action(&mut self, a: Action, p: Pt) {
        self.ui.startup.invalidate_layout();
        self.ui.startup.wheel.clear();
        use Action::*;
        if self.show[START] {
            self.dirty[START] = true;
            self.focus = Some(START);
        }
        let mut save = false;
        match a {
            Page(page) => {
                self.ui.startup.page = page;
                self.start_reset();
            }
            Back => {
                if self.ui.startup.editing.take().is_some() {
                    return;
                }
                if self.ui.query.is_empty() {
                    self.ui.startup.page = if self.ui.startup.page == crate::start::Page::Index {
                        crate::start::Page::All
                    } else {
                        crate::start::Page::Home
                    };
                }
                self.start_reset();
            }
            Jump(y) => {
                self.ui.startup.page = crate::start::Page::All;
                self.ui.scroll[START] = y;
                self.ui.startup.keyboard = false;
            }
            Mode(n) => {
                self.ui.cfg.set("StartView", n);
                self.changed("StartView");
                self.ui.filter();
                self.ui.startup.keyboard = false;
            }
            Expand => {
                self.ui
                    .cfg
                    .set("StartExpand", (!self.ui.cfg.on("StartExpand")) as i32);
                self.changed("StartExpand");
                self.ui.scroll[START] = 0;
            }
            Filter(tab) => {
                self.ui.startup.tab = tab;
                self.ui.startup.keyboard = false;
                self.ui.filter();
            }
            Settings => {
                self.open(OPTIONS, true);
                self.act(OPTIONS, Act::Section(4), 0, p);
            }
            Add => self.menu("@add", p),
            Personal => self.menu("@user", p),
            Pick(folder) => {
                if self.picker.is_none() {
                    self.ui.startup.pick = true;
                    self.pick_file(false, folder);
                }
            }
            Refresh => {
                self.refresh_catalog();
                self.ui.scroll[START] = 0;
            }
            Pin(id) => {
                if self.ui.apps.system(&id) {
                    return;
                }
                self.ui.startup.book.toggle(&id);
                save = true;
            }
            First(id) | Out(id) => {
                if self.ui.apps.system(&id) {
                    return;
                }
                self.ui.startup.book.first(&id);
                self.ui.startup.page = crate::start::Page::Home;
                self.ui.scroll[START] = 0;
                save = true;
            }
            Rename(k) => {
                if let Some(g) = self.ui.startup.book.groups.get(&k) {
                    self.ui.startup.editing = Some((k, g.name.clone()));
                    self.ui.startup.selected_text = true;
                }
            }
            SaveName => {
                if let Some((id, name)) = self.ui.startup.editing.take() {
                    if safe(name.trim()) {
                        if let Some(g) = self.ui.startup.book.groups.get_mut(&id) {
                            g.name = name.trim().to_string();
                            save = true;
                        }
                    }
                }
                self.ui.startup.selected_text = false;
            }
            Ungroup(id) => {
                self.ui.startup.book.ungroup(&id);
                self.ui.startup.page = crate::start::Page::Home;
                save = true;
            }
            Hide(id) => {
                let list = &mut self.ui.startup.book.hidden;
                if !list.contains(&id) {
                    list.push(id);
                }
                save = true;
            }
            Reset => {
                let b = &mut self.ui.startup.book;
                b.added.clear();
                b.launches.clear();
                b.hidden = self.ui.startup.docs.clone();
                self.ui.startup.page = crate::start::Page::Home;
                self.ui.scroll[START] = 0;
                save = true;
            }
            Admin(path) => {
                self.dismiss();
                if !self.qa
                    && Path::new(&path).is_absolute()
                    && path.to_ascii_lowercase().ends_with(".exe")
                    && path != crate::suite::FILES
                {
                    use windows::{
                        core::{w, PCWSTR},
                        Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
                    };
                    let ok = unsafe {
                        ShellExecuteW(
                            None,
                            w!("runas"),
                            PCWSTR(crate::wide(&path).as_ptr()),
                            PCWSTR::null(),
                            PCWSTR::null(),
                            SW_SHOWNORMAL,
                        )
                    };
                    if (ok.0 as isize) <= 32 {
                        self.toast("Запуск отменён или недоступен");
                    }
                }
            }
            MoreSearch | Online => {
                let q = escape(self.ui.query.trim());
                if q.is_empty() {
                    return;
                }
                self.dismiss();
                let link = if matches!(a, MoreSearch) {
                    format!("search-ms:query={q}")
                } else {
                    format!("https://www.bing.com/search?q={q}")
                };
                if !self.qa && !shell(&link) {
                    self.toast("Не удалось открыть поиск");
                }
            }
            ManageApps => {
                self.dismiss();
                if !self.qa {
                    shell("ms-settings:appsfeatures");
                }
            }
            Session(n, false) => self.menu(&format!("@confirm{n}"), p),
            Session(n, true) => {
                self.dismiss();
                if !self.qa && !session(n) {
                    self.toast("Действие недоступно на этом компьютере");
                }
            }
            Classic => {
                self.dismiss();
                if !self.qa {
                    std::thread::spawn(|| unsafe {
                        use windows::Win32::{System::Com::*, UI::Shell::*};
                        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                        if let Ok(s) = CoCreateInstance::<_, IShellDispatch>(
                            &Shell,
                            None,
                            CLSCTX_INPROC_SERVER,
                        ) {
                            let _ = s.ShutdownWindows();
                        }
                        CoUninitialize();
                    });
                }
            }
            Scroll => {}
        }
        if save {
            self.store_start();
            if let crate::start::Page::Group(k) = &self.ui.startup.page {
                if !self.ui.startup.book.groups.contains_key(k) {
                    self.ui.startup.page = crate::start::Page::Home;
                }
            }
            self.ui.filter();
            self.dirty[START] = true;
        }
    }
    pub fn start_keyboard(&mut self, k: usize) -> bool {
        if k == 27 {
            if self.show[MENU] {
                self.set(MENU, false);
                self.focus = Some(START);
            } else if self.ui.startup.editing.is_some()
                || !self.ui.query.is_empty()
                || matches!(
                    self.ui.startup.page,
                    Page::Group(_) | Page::Index | Page::More
                )
            {
                self.start_action(Action::Back, cursor());
            } else {
                self.dismiss();
            }
            return true;
        }
        if k == 13 && self.ui.startup.editing.is_some() {
            self.start_action(Action::SaveName, cursor());
            return true;
        }
        if k == 65 && key(17) {
            self.ui.startup.selected_text = true;
            self.dirty[START] = true;
            return true;
        }
        if k == 9 {
            if !self.ui.query.is_empty() {
                self.start_action(
                    Action::Filter((self.ui.startup.tab + if key(16) { 4 } else { 1 }) % 5),
                    cursor(),
                );
            } else {
                self.start_action(
                    Action::Page(if self.ui.startup.page == Page::All {
                        Page::Home
                    } else {
                        Page::All
                    }),
                    cursor(),
                );
            }
            return true;
        }
        if k == 116 {
            self.refresh_catalog();
            return true;
        }
        if !matches!(k, 13 | 33..=40 | 93 | 121) {
            return false;
        }
        let nodes = &self.ui.startup.nav;
        if nodes.is_empty() {
            return true;
        }
        let current = self.ui.selected.min(nodes.len() - 1);
        let n = &nodes[current];
        if matches!(k, 13 | 93 | 121) {
            if k == 13 {
                let a = n.a.clone();
                self.act(START, a, 0, cursor());
            } else if let Act::Launch(id) = n.a.clone() {
                if let Some(f) = &self.frame[START] {
                    let p = Pt {
                        x: f.x + sc(n.x + n.w / 2, f.k),
                        y: f.y + sc(TOP + n.y - self.ui.scroll[START] + n.h / 2, f.k),
                    };
                    self.menu(&id, p);
                }
            }
            return true;
        }
        let i = match k {
            35 => nodes.len() - 1,
            36 => 0,
            37 => current.saturating_sub(1),
            39 => (current + 1).min(nodes.len() - 1),
            _ => {
                let down = matches!(k, 34 | 40);
                let target = n.y
                    + if matches!(k, 33 | 34) {
                        if down {
                            ROOM
                        } else {
                            -ROOM
                        }
                    } else if down {
                        1
                    } else {
                        -1
                    };
                nodes
                    .iter()
                    .enumerate()
                    .filter(|(_, v)| if down { v.y > n.y } else { v.y < n.y })
                    .min_by_key(|(_, v)| {
                        1000 * (v.y - target).abs() + (v.x + v.w / 2 - n.x - n.w / 2).abs()
                    })
                    .map_or(current, |v| v.0)
            }
        };
        let n = &nodes[i];
        self.ui.selected = i;
        self.ui.startup.keyboard = true;
        self.ui.scroll[START] = self.ui.scroll[START].clamp((n.y + n.h - ROOM).max(0), n.y);
        self.dirty[START] = true;
        true
    }
    pub fn menu_keyboard(&mut self, k: usize) -> bool {
        if k == 27 {
            self.set(MENU, false);
            if self.show[START] {
                self.focus = Some(START);
            }
            return true;
        }
        let Some(f) = self.frame[MENU].as_ref() else {
            return false;
        };
        let n = f.hits.len();
        if n == 0 {
            return false;
        }
        match k {
            38 | 40 => {
                let i = self
                    .ui
                    .startup
                    .menu_key
                    .map_or(if k == 38 { n - 1 } else { 0 }, |j| {
                        (j + if k == 38 { n - 1 } else { 1 }) % n
                    });
                self.ui.startup.menu_key = Some(i);
                self.dirty[MENU] = true;
                true
            }
            13 => {
                if let Some(hit) = self.ui.startup.menu_key.and_then(|i| f.hits.get(i)) {
                    let a = hit.a.clone();
                    self.act(MENU, a, 0, self.ui.at);
                }
                true
            }
            _ => false,
        }
    }
}
pub const POWER_LABELS: [&str; 6] = [
    "Заблокировать",
    "Выйти из учётной записи",
    "Спящий режим",
    "Завершить работу",
    "Перезагрузить",
    "Сменить пользователя",
];
fn session(n: u8) -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn LockWorkStation() -> i32;
    }
    #[link(name = "powrprof")]
    extern "system" {
        fn SetSuspendState(hibernate: u8, force: u8, disable_wake: u8) -> u8;
    }
    match n {
        0 | 5 => unsafe { LockWorkStation() != 0 },
        2 => unsafe { SetSuspendState(0, 0, 0) != 0 },
        1 | 3 | 4 => {
            use std::os::windows::process::CommandExt;
            let Some(root) = std::env::var_os("SystemRoot") else {
                return false;
            };
            let mut cmd =
                std::process::Command::new(PathBuf::from(root).join("System32\\shutdown.exe"));
            if n == 1 {
                cmd.arg("/l");
            } else {
                cmd.args([if n == 3 { "/s" } else { "/r" }, "/t", "0"]);
            }
            cmd.creation_flags(0x08000000).spawn().is_ok()
        }
        _ => false,
    }
}
