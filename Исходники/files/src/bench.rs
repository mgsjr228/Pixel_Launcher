//! Explicit, isolated self-check. Only files created by this run are used for I/O tests.
use crate::{model::*, ops::*, paint::Canvas, win::*, App};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::mpsc,
    time::Instant,
};
#[repr(C)]
#[derive(Default)]
struct Memory {
    size: u32,
    faults: u32,
    peak: usize,
    ws: usize,
    paged_peak: usize,
    paged: usize,
    nonpaged_peak: usize,
    nonpaged: usize,
    commit: usize,
    commit_peak: usize,
    private: usize,
}
#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentProcess() -> H;
    fn GetSystemTimePreciseAsFileTime(t: &mut u64);
    fn GetProcessTimes(
        h: H,
        created: &mut u64,
        end: &mut u64,
        kernel: &mut u64,
        user: &mut u64,
    ) -> i32;
    fn K32GetProcessMemoryInfo(h: H, out: &mut Memory, size: u32) -> i32;
}
fn times() -> (u64, u64) {
    unsafe {
        let (mut a, mut k, mut u) = (0, 0, 0);
        GetProcessTimes(GetCurrentProcess(), &mut a, &mut 0, &mut k, &mut u);
        (a, k + u)
    }
}
pub fn process_age() -> f64 {
    let mut stamp = 0;
    unsafe {
        GetSystemTimePreciseAsFileTime(&mut stamp);
    }
    stamp.saturating_sub(times().0) as f64 / 10000.
}
pub fn peak_ws() -> usize {
    unsafe {
        let size = std::mem::size_of::<Memory>() as u32;
        let mut m = Memory {
            size,
            ..Default::default()
        };
        K32GetProcessMemoryInfo(GetCurrentProcess(), &mut m, size);
        m.peak
    }
}
fn mem() -> String {
    unsafe {
        let size = std::mem::size_of::<Memory>() as u32;
        let mut m = Memory {
            size,
            ..Default::default()
        };
        K32GetProcessMemoryInfo(GetCurrentProcess(), &mut m, size);
        format!(
            "ws={} private={} peak_ws={} peak_commit={}",
            m.ws, m.private, m.peak, m.commit_peak
        )
    }
}
pub struct Bench {
    dir: PathBuf,
    step: usize,
    clock: Instant,
    cpu: u64,
    rx: Option<mpsc::Receiver<String>>,
    samples: Vec<f64>,
    frames: u64,
    cold: bool,
}
impl Bench {
    pub fn new() -> Self {
        let dir = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join(format!("Checks-{}-{}", std::process::id(), now()));
        fs::create_dir(&dir).unwrap();
        let log = dir.join("panic.log");
        std::panic::set_hook(Box::new(move |e| {
            let _ = fs::write(&log, e.to_string());
        }));
        Self {
            dir,
            step: 0,
            clock: Instant::now(),
            cpu: 0,
            rx: None,
            samples: vec![],
            frames: 0,
            cold: std::env::args_os().nth(2).is_none(),
        }
    }
    fn log(&self, s: &str) {
        let mut f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.dir.join("report.txt"))
            .unwrap();
        writeln!(f, "{s}").unwrap();
    }
    fn make(&mut self, h: H) {
        let path = self.dir.clone();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let result = (|| -> std::io::Result<()> {
                for n in [100, 1000, 10000] {
                    let dest = path.join(n.to_string());
                    fs::create_dir(&dest)?;
                    for k in 0..n {
                        let f = fs::File::create_new(dest.join(format!("Файл {k:05}.txt")))?;
                        drop(f);
                    }
                }
                let sample = path.join("Проекты");
                fs::create_dir(&sample)?;
                for name in ["Архив", "Дизайн", "Материалы", "Презентации", "Фотографии"]
                {
                    fs::create_dir(sample.join(name))?;
                }
                for (name, len) in [
                    ("Бюджет.xlsx", 52195u64),
                    ("Встреча с командой.mp4", 12736021),
                    ("Заметки.txt", 7253),
                    ("Каталог.pdf", 2560866),
                    ("Концепция.png", 2293887),
                    ("Макет.fig", 3044587),
                    ("Музыка.mp3", 4537203),
                    ("План проекта.docx", 15366),
                    ("Слайды.zip", 1303132),
                ] {
                    let f = fs::File::create_new(sample.join(name))?;
                    f.set_len(len)?;
                }
                Ok(())
            })();
            let _ = tx.send(result.map_or_else(|e| e.to_string(), |_| "fixtures".to_string()));
            post(h, PULSE);
        });
    }
    fn ops(&mut self, h: H) {
        let path = self.dir.clone();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let result = check_operations(h, &path);
            let _ = tx.send(result.unwrap_or_else(|e| format!("FAIL {e}")));
            post(h, PULSE);
        });
    }
}
fn check_operations(h: H, root: &Path) -> Result<String, String> {
    let deep = root
        .join("длинный путь ".repeat(12).trim())
        .join("Документы ".repeat(13).trim());
    fs::create_dir_all(&deep).map_err(|e| e.to_string())?;
    let long_file = deep.join("Файл 🧭.txt");
    fs::File::create_new(&long_file).map_err(|e| e.to_string())?;
    if long_file.as_os_str().len() < 260
        || fs::read_dir(&deep).map_err(|e| e.to_string())?.count() != 1
    {
        return Err("long path".into());
    }
    let original = root.join("Тест • 🦀.txt");
    let renamed = root.join("Переименован.txt");
    let dir = root.join("Назначение");
    let write = || -> std::io::Result<()> {
        fs::File::create_new(&original)?.write_all(b"Pixel Files test")
    };
    write().map_err(|e| e.to_string())?;
    let run = |job| crate::bridge::dispatch(h, &job, &Status::default());
    run(Job::Create(root.to_owned(), "Назначение".into()))?;
    if !dir.is_dir() {
        return Err("create".into());
    }
    run(Job::Rename(original.clone(), "Переименован.txt".into()))?;
    if !renamed.is_file() || original.exists() {
        return Err("rename".into());
    }
    let copy = Job::Transfer(vec![renamed.clone()], dir.clone(), false);
    let status = Status::default();
    status.stop();
    if crate::bridge::dispatch(h, &copy, &status).is_ok() || dir.join("Переименован.txt").exists()
    {
        return Err("cancel".into());
    }
    run(copy)?;
    let duplicate = dir.join("Переименован.txt");
    if fs::read(&duplicate).unwrap_or_default() != b"Pixel Files test" || !renamed.exists() {
        return Err("copy".into());
    }
    run(Job::Rename(
        duplicate,
        "Pixel Files — тест корзины.txt".into(),
    ))?;
    let moved = root.join("Pixel Files — тест корзины.txt");
    run(Job::Transfer(
        vec![dir.join("Pixel Files — тест корзины.txt")],
        root.to_owned(),
        true,
    ))?;
    if !moved.is_file() || !renamed.exists() {
        return Err("move".into());
    }
    run(Job::Recycle(vec![moved.clone()]))?;
    if moved.exists() || !renamed.exists() {
        return Err("recycle".into());
    }
    Ok("PASS long path read + Shell create + Unicode rename + cancelled copy + copy + move + recycle".into())
}
impl App {
    fn shot(&mut self, b: &Bench, name: &str, w: i32, h: i32, k: f32) {
        let (ow, oh, ok) = (self.w, self.ht, self.k);
        (self.w, self.ht, self.k) = (w, h, k);
        let mut c = Canvas::new(w, h, k);
        self.nav_start = 0;
        self.anim_start = 0;
        self.draw(&mut c, Rect::new(0, 0, w, h));
        assert!(c.png(&b.dir.join(format!("{name}.png"))));
        b.log(&format!("PNG {name} {}x{}", c.w, c.h));
        drop(c);
        (self.w, self.ht, self.k) = (ow, oh, ok);
        self.redraw();
    }
    pub fn bench_step(&mut self) {
        let Some(mut b) = self.test.take() else {
            return;
        };
        let h = self.h;
        match b.step {
            0 => {
                if self.frames == 0 {
                    timer(h, 3, 30);
                } else {
                    b.log(&format!(
                        "start process_to_frame_ms={:.3} main_to_frame_ms={:.3} {}",
                        self.startup,
                        self.initial,
                        mem()
                    ));
                    b.step = 1;
                    timer(h, 3, 950);
                }
            }
            1 => {
                b.log(&format!(
                    "ready places={} disks={} {}",
                    self.places.len(),
                    self.disks.len(),
                    mem()
                ));
                if !b.cold {
                    b.log("DONE");
                    post(h, 0x10);
                    return;
                }
                b.cpu = times().1;
                b.clock = Instant::now();
                b.step = 2;
                timer(h, 3, 5000);
            }
            2 => {
                let cpu_ms = (times().1 - b.cpu) as f64 / 10000.;
                let secs = b.clock.elapsed().as_secs_f64();
                b.log(&format!(
                    "idle seconds={secs:.3} cpu_ms={cpu_ms:.3} percent_one_core={:.4} {}",
                    cpu_ms / (secs * 10.),
                    mem()
                ));
                b.step = 3;
                b.make(h);
            }
            3 => {
                if let Some(s) = b.rx.as_ref().and_then(|v| v.try_recv().ok()) {
                    assert_eq!(s, "fixtures");
                    b.step = 4;
                    self.go(Some(b.dir.join("100")));
                }
            }
            4..=12 => {
                if self.pending.is_none() && !self.loaded {
                    let ns = [100, 1000, 10000];
                    let n = ns[(b.step - 4) / 3];
                    assert_eq!(self.files.len(), n);
                    b.log(&format!(
                        "folder {n} first_sorted_frame_ms={:.3} {}",
                        self.last_ms,
                        mem()
                    ));
                    if b.step == 12 {
                        b.step = 13;
                        timer(h, 3, 260);
                    } else {
                        b.step += 1;
                        self.go(Some(b.dir.join(ns[(b.step - 4) / 3].to_string())));
                    }
                }
            }
            13 => {
                if b.frames == 0 {
                    b.frames = self.frames;
                    b.log(&format!(
                        "before_scroll frames={} tabs={} modal={} grid={} max={} count={}",
                        self.frames,
                        self.tabs.len(),
                        self.modal.is_some(),
                        self.current().grid,
                        self.geo.max,
                        self.list.len()
                    ));
                    assert!(self.modal.is_none() && self.geo.max > 0 && self.tabs.len() == 1);
                } else {
                    b.samples.push(b.clock.elapsed().as_secs_f64() * 1000.);
                }
                if b.samples.len() < 100 {
                    b.clock = Instant::now();
                    self.event(0x20a, ((-120i16) as u16 as usize) << 16, 0);
                    post(h, PULSE);
                    self.test = Some(b);
                    return;
                }
                let frames = b.frames;
                let mut samples = std::mem::take(&mut b.samples);
                samples.sort_by(f64::total_cmp);
                b.log(&format!(
                    "scroll frames={} y={} p50_ms={:.3} p95_ms={:.3} max_ms={:.3} {}",
                    self.frames - frames,
                    self.current().scroll,
                    samples[49],
                    samples[94],
                    samples[99],
                    mem()
                ));
                assert!(self.current().scroll > 0 && self.frames > frames);
                self.cur().query = "09999".into();
                self.filter();
                assert_eq!(self.list.len(), 1);
                self.go(Some(b.dir.join("10000")));
                self.go(Some(b.dir.join("Проекты")));
                b.step = 14;
            }
            14 => {
                if self.pending.is_none() && !self.loaded {
                    assert_eq!(self.files.len(), 14);
                    b.log("PASS name filter and superseded request");
                    self.select(0, false, false);
                    self.select(2, true, false);
                    assert_eq!(self.sel.len(), 2);
                    let before = self.selected();
                    let generation = self
                        .readers
                        .epoch
                        .load(std::sync::atomic::Ordering::Relaxed);
                    self.act(A::Sort(crate::data::Sort::Name), 0, 0);
                    assert!(
                        self.pending.is_none()
                            && before.iter().all(|p| self.selected().contains(p))
                    );
                    assert_eq!(
                        generation,
                        self.readers
                            .epoch
                            .load(std::sync::atomic::Ordering::Relaxed)
                    );
                    self.act(A::Sort(crate::data::Sort::Name), 0, 0);
                    self.scroll_to = None;
                    self.cur().scroll = 45;
                    self.history(true);
                    assert_eq!(self.path(), Some(b.dir.join("10000")));
                    self.history(false);
                    assert_eq!(self.current().scroll, 45);
                    assert_eq!(self.preserve.len(), 2);
                    self.new_tab(None);
                    assert_eq!(self.tabs.len(), 2);
                    assert!(self.modal.is_none() && !self.changing);
                    self.act(A::Close(1), 0, 0);
                    assert_eq!(self.tabs.len(), 1);
                    self.act(A::Reopen, 0, 0);
                    assert_eq!(self.tabs.len(), 2);
                    b.log("PASS close and reopen tab");
                    self.act(A::Tab(0), 0, 0);
                    b.step = 15;
                }
            }
            15 => {
                if self.pending.is_none() && !self.loaded {
                    assert_eq!(self.files.len(), 14);
                    assert_eq!(self.sel.len(), 2);
                    self.sel.clear();
                    self.cur().scroll = 0;
                    b.log("PASS multiselect, in-memory sort, history, selection, tab restore");
                    self.event(0x102, 'Д' as usize, 0);
                    assert_eq!(self.entry(self.cursor).unwrap().name, "Дизайн");
                    self.scroll_to = None;
                    self.sel.clear();
                    b.log("PASS incremental keyboard selection");
                    b.step = 16;
                    b.ops(h);
                }
            }
            16 => {
                if let Some(s) = b.rx.as_ref().and_then(|v| v.try_recv().ok()) {
                    b.log(&s);
                    b.log(&format!(
                        "post_io {} worker_peak_ws={}",
                        mem(),
                        crate::bridge::PEAK.load(std::sync::atomic::Ordering::Relaxed)
                    ));
                    self.motion = false;
                    self.tabs = vec![
                        Tab::default(),
                        Tab {
                            path: Some(b.dir.join("Проекты")),
                            ..Default::default()
                        },
                    ];
                    self.tab = 0;
                    self.shot(&b, "home", 1100, 720, 1.);
                    self.settings();
                    self.shot(&b, "settings", 1000, 660, 1.);
                    self.act(A::Customize(0, 1), 0, 0);
                    assert_eq!(self.prefs.view[0], 1);
                    self.act(A::Customize(0, 0), 0, 0);
                    self.act(A::PrefPage(1), 0, 0);
                    self.shot(&b, "appearance", 920, 620, 1.);
                    self.act(A::PrefPage(2), 0, 0);
                    self.shot(&b, "integration", 510, 365, 1.);
                    self.keyboard = A::None;
                    self.modal = Some(Modal::ConfirmDefault(true));
                    self.shot(&b, "confirm", 540, 365, 1.);
                    self.modal = None;
                    self.tab = 1;
                    self.shot(&b, "list", 1100, 720, 1.);
                    let origin = self.path();
                    let point = |x: i32, k: f32| ((25. * k) as H) << 16 | (x as f32 * k) as H;
                    self.event(0x201, 1, point(474, self.k));
                    self.event(0x202, 0, point(292, self.k));
                    assert_eq!(self.tab, 0);
                    assert_eq!(self.path(), origin);
                    self.shot(&b, "tabs", 1100, 720, 1.);
                    self.event(0x201, 1, point(292, self.k));
                    self.event(0x202, 0, point(474, self.k));
                    assert_eq!(self.tab, 1);
                    b.log("PASS live tab reorder and active tab identity");
                    let body = self.geo.body;
                    let step = self.geo.step;
                    let point = |x: i32, y: i32| -> H {
                        ((y as f32 * self.k) as H) << 16 | (x as f32 * self.k) as H
                    };
                    let first = point(body.r - 35, body.y + 8);
                    let last = point(body.x + 40, body.y + step * 3 + 10);
                    self.event(0x201, 1, first);
                    self.event(0x200, 1, last);
                    self.event(0x202, 0, last);
                    assert_eq!(self.sel.len(), 4);
                    self.shot(&b, "selection", 1100, 720, 1.);
                    self.dropped_on(self.selected(), A::Tab(1), false);
                    assert!(matches!(self.modal, Some(Modal::Drop(..))));
                    self.modal = None;
                    self.prefs.view[1] = 2;
                    self.prefs.view[0] = 1;
                    self.shot(&b, "compact", 840, 508, 1.);
                    self.prefs.view[1] = 0;
                    self.prefs.view[0] = 0;
                    b.log("PASS rubber-band mouse events, tab drop confirmation, custom controls");
                    self.sel.clear();
                    self.prefs.dark = true;
                    self.cur().grid = true;
                    self.select(1, false, false);
                    self.shot(&b, "grid", 1100, 720, 1.);
                    self.shot(&b, "narrow", 534, 480, 1.5);
                    self.prefs.view[2] = 1;
                    self.shot(&b, "expanded", 1100, 720, 1.);
                    self.prefs.view[2] = 0;
                    self.prefs.view[8] = 1;
                    self.shot(&b, "small", 760, 460, 1.);
                    self.prefs.view[8] = 2;
                    self.shot(&b, "large", 1030, 680, 1.);
                    self.prefs.view[8] = 0;
                    self.menu(480, 241, A::Item(1));
                    self.shot(&b, "menu", 960, 600, 1.25);
                    self.popup = None;
                    self.act(A::Rename, 0, 0);
                    self.shot(&b, "dialog", 900, 580, 1.);
                    self.modal = None;
                    self.focus = Focus::List;
                    self.prefs.dark = false;
                    self.sel.clear();
                    self.cur().grid = false;
                    self.focus = Focus::Search;
                    self.edit.set("Заметки".into(), false);
                    self.cur().query = "Заметки".into();
                    self.filter();
                    self.shot(&b, "search", 854, 480, 1.5);
                    self.focus = Focus::List;
                    self.cur().query.clear();
                    self.files.clear();
                    self.filter();
                    self.shot(&b, "empty", 900, 560, 1.);
                    self.error = "Отказано в доступе".into();
                    self.shot(&b, "denied", 520, 365, 1.);
                    for (w, h) in [(1280, 720), (1920, 1080), (3440, 1440)] {
                        for k in [1f32, 1.25, 1.5] {
                            let (lw, lh) = ((w as f32 / k) as i32, (h as f32 / k) as i32);
                            (self.w, self.ht, self.k) = (lw, lh, k);
                            let mut c = Canvas::new(lw, lh, k);
                            self.draw(&mut c, Rect::new(0, 0, lw, lh));
                            assert!(self.geo.body.h() > 0);
                            assert!(self
                                .hits
                                .iter()
                                .filter(|hit| matches!(
                                    hit.a,
                                    A::Exit | A::Tab(_) | A::Find | A::Create
                                ))
                                .all(|hit| hit.r.x >= 0 && hit.r.r <= lw && hit.r.b <= lh));
                        }
                    }
                    b.log("PASS 9 window size and DPI combinations");
                    b.log(&format!("after_visuals {}", mem()));
                    b.log("DONE");
                    post(h, 0x10);
                }
            }
            _ => {}
        }
        self.test = Some(b);
    }
}
