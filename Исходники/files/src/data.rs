use crate::{ops, win::*};
use std::{
    ffi::OsString,
    fs,
    os::windows::{ffi::OsStringExt, fs::MetadataExt},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering::Relaxed},
        mpsc::{self, Receiver, Sender},
        Arc, Condvar, Mutex,
    },
    thread,
};
use windows::Win32::{System::Com::CoTaskMemFree, UI::Shell::*};
#[derive(Clone, Debug)]
pub struct Place {
    pub path: PathBuf,
    pub name: String,
    pub icon: u32,
    pub kind: usize,
    pub space: Option<(u64, u64)>,
}
pub fn display(p: &Path) -> String {
    p.file_name()
        .unwrap_or(p.as_os_str())
        .to_string_lossy()
        .to_string()
}
#[link(name = "kernel32")]
extern "system" {
    fn GetLogicalDrives() -> u32;
    fn GetDriveTypeW(s: *const u16) -> u32;
    fn GetDiskFreeSpaceExW(s: *const u16, avail: *mut u64, total: &mut u64, free: &mut u64) -> i32;
}
pub fn places(tx: Sender<Reply>, h: H) {
    thread::spawn(move || unsafe {
        let mut places = Vec::new();
        for (i, (folder, name, glyph)) in [
            (FOLDERID_Desktop, "Рабочий стол", 0xe770),
            (FOLDERID_Downloads, "Загрузки", 0xe896),
            (FOLDERID_Documents, "Документы", 0xe8a5),
            (FOLDERID_Pictures, "Изображения", 0xe91b),
            (FOLDERID_Music, "Музыка", 0xe8d6),
            (FOLDERID_Videos, "Видео", 0xe8b2),
        ]
        .into_iter()
        .enumerate()
        {
            if let Ok(p) = SHGetKnownFolderPath(&folder, KF_FLAG_DONT_VERIFY, None) {
                let path = PathBuf::from(OsString::from_wide(p.as_wide()));
                CoTaskMemFree(Some(p.0.cast()));
                places.push(Place {
                    path,
                    name: name.into(),
                    icon: glyph,
                    kind: i,
                    space: None,
                });
            }
        }
        send(&tx, h, Reply::Places(places));
        let mask = GetLogicalDrives();
        for i in 0..26 {
            if mask & (1 << i) == 0 {
                continue;
            }
            let s = format!("{}:\\", (65 + i as u8) as char);
            let path = PathBuf::from(&s);
            let tx = tx.clone();
            thread::spawn(move || {
                let key = crate::wide(&s);
                let kind = GetDriveTypeW(key.as_ptr());
                let mut total = 0;
                let mut free = 0;
                let space = if kind == 3
                    && GetDiskFreeSpaceExW(
                        key.as_ptr(),
                        std::ptr::null_mut(),
                        &mut total,
                        &mut free,
                    ) != 0
                    && total > 0
                {
                    Some((free.min(total), total))
                } else {
                    None
                };
                let title = match kind {
                    2 => "USB-накопитель",
                    3 => "Локальный диск",
                    4 => "Сетевой диск",
                    5 => "Дисковод",
                    _ => "Диск",
                };
                send(
                    &tx,
                    h,
                    Reply::Drive(Place {
                        name: format!("{title} ({})", &s[..2]),
                        path,
                        icon: if kind == 2 { 0xe88e } else { 0xeda2 },
                        kind: 6,
                        space,
                    }),
                );
            });
        }
    });
}
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    #[default]
    Name,
    Date,
    Size,
    Type,
}
impl Sort {
    pub fn name(self) -> &'static str {
        match self {
            Self::Name => "Имя",
            Self::Date => "Дата изменения",
            Self::Size => "Размер",
            Self::Type => "Тип",
        }
    }
}
pub struct File {
    pub os: OsString,
    pub name: String,
    pub lower: String,
    pub dir: bool,
    pub link: bool,
    pub bytes: u64,
    pub stamp: u64,
}
impl File {
    pub fn ext(&self) -> &str {
        if self.dir {
            ""
        } else {
            self.lower.rsplit_once('.').map_or("", |p| p.1)
        }
    }
    pub fn kind(&self) -> String {
        if self.link && self.dir {
            "Ссылка на папку".into()
        } else if self.dir {
            "Папка".into()
        } else if self.ext() == "lnk" {
            "Ярлык".into()
        } else if self.ext().is_empty() {
            "Файл".into()
        } else {
            self.ext().to_uppercase()
        }
    }
}
pub fn size(n: u64) -> String {
    if n < 1024 {
        return format!("{n} Б");
    }
    let mut x = n as f64;
    let mut k = 0;
    while x >= 1024. && k < 5 {
        x /= 1024.;
        k += 1;
    }
    let u = ["Б", "КБ", "МБ", "ГБ", "ТБ", "ПБ"][k];
    if x >= 100. {
        format!("{x:.0} {u}")
    } else {
        format!("{x:.1} {u}").replace('.', ",")
    }
}
pub fn order(entries: &mut [File], sort: Sort, desc: bool) {
    entries.sort_unstable_by(|a, b| {
        b.dir.cmp(&a.dir).then_with(|| {
            let r = match sort {
                Sort::Name => a.lower.cmp(&b.lower),
                Sort::Date => a.stamp.cmp(&b.stamp),
                Sort::Size => a.bytes.cmp(&b.bytes),
                Sort::Type => a.ext().cmp(b.ext()),
            }
            .then_with(|| a.lower.cmp(&b.lower))
            .then_with(|| a.name.cmp(&b.name));
            if desc {
                r.reverse()
            } else {
                r
            }
        })
    });
}
pub struct Listing {
    pub files: Vec<File>,
    pub unreadable: usize,
}
pub struct Request {
    pub id: u64,
    pub path: PathBuf,
    pub sort: Sort,
    pub desc: bool,
    pub hidden: bool,
}
pub enum Reply {
    Change(u64),
    Integration(Result<(), String>),
    NewFile(Result<PathBuf, String>),
    Places(Vec<Place>),
    Drive(Place),
    Read(u64, Result<Listing, String>),
    Complete(Result<(), String>),
    OpenError,
    Count(u64, usize),
}
pub fn send(tx: &Sender<Reply>, h: H, value: Reply) {
    if tx.send(value).is_ok() {
        post(h, WAKE);
    }
}
fn scan(
    req: &Request,
    epoch: &AtomicU64,
    h: H,
    tx: &Sender<Reply>,
) -> Option<Result<Listing, String>> {
    let dir = match fs::read_dir(&req.path) {
        Ok(d) => d,
        Err(e) => return Some(Err(e.to_string())),
    };
    let mut files = Vec::new();
    let mut unreadable = 0;
    let mut progress = std::time::Instant::now();
    for e in dir {
        if epoch.load(Relaxed) != req.id {
            return None;
        }
        let Ok(entry) = e else {
            unreadable += 1;
            continue;
        };
        // DirEntry uses directory enumeration metadata on Windows, without following links.
        let Ok(meta) = entry.metadata() else {
            unreadable += 1;
            continue;
        };
        let attr = meta.file_attributes();
        if !req.hidden && attr & 6 != 0 {
            continue;
        }
        let os = entry.file_name();
        let name = os.to_string_lossy().into_owned();
        let lower = name.to_lowercase();
        files.push(File {
            os,
            name,
            lower,
            dir: attr & 16 != 0,
            link: attr & 0x400 != 0,
            bytes: meta.file_size(),
            stamp: meta.last_write_time(),
        });
        if files.len() % 128 == 0 && progress.elapsed().as_millis() > 150 {
            send(tx, h, Reply::Count(req.id, files.len()));
            progress = std::time::Instant::now();
        }
    }
    if epoch.load(Relaxed) != req.id {
        return None;
    }
    order(&mut files, req.sort, req.desc);
    Some(Ok(Listing { files, unreadable }))
}
// A single replaceable request slot and two readers keep one slow path from blocking the next.
pub struct Readers {
    slot: Arc<(Mutex<Option<Request>>, Condvar)>,
    pub epoch: Arc<AtomicU64>,
    pub tx: Sender<Reply>,
    pub rx: Receiver<Reply>,
}
impl Readers {
    pub fn new(h: H) -> Self {
        let (tx, rx) = mpsc::channel();
        let epoch = Arc::new(AtomicU64::new(0));
        let slot = Arc::new((Mutex::new(None::<Request>), Condvar::new()));
        for _ in 0..2 {
            let (q, s, e) = (slot.clone(), tx.clone(), epoch.clone());
            thread::spawn(move || loop {
                let req = {
                    let mut g = q.0.lock().unwrap();
                    while g.is_none() {
                        g = q.1.wait(g).unwrap();
                    }
                    g.take().unwrap()
                };
                if let Some(result) = scan(&req, &e, h, &s) {
                    if e.load(Relaxed) == req.id {
                        send(&s, h, Reply::Read(req.id, result));
                    }
                }
            });
        }
        Self {
            tx,
            rx,
            epoch,
            slot,
        }
    }
    pub fn cancel(&self) {
        self.epoch.fetch_add(1, Relaxed);
        *self.slot.0.lock().unwrap() = None;
    }
    pub fn submit(&self, path: PathBuf, sort: Sort, desc: bool, hidden: bool) -> u64 {
        let id = self.epoch.fetch_add(1, Relaxed) + 1;
        *self.slot.0.lock().unwrap() = Some(Request {
            id,
            path,
            sort,
            desc,
            hidden,
        });
        self.slot.1.notify_one();
        id
    }
    pub fn operation(&self, h: H, job: ops::Job, status: ops::Status) {
        let s = self.tx.clone();
        thread::spawn(move || {
            send(
                &s,
                h,
                Reply::Complete(crate::bridge::dispatch(h, &job, &status)),
            )
        });
    }
}
#[derive(Default)]
pub struct Prefs {
    // Row size, sidebar, toolbar, theme, accent, motion, type, status, tile size, tile details.
    pub view: [u8; 10],
    pub dark: bool,
    pub separate: bool,
    pub shortcut: bool,
    pub grid: bool,
    pub hidden: bool,
    pub favorites: Vec<PathBuf>,
}
impl Prefs {
    pub fn path() -> PathBuf {
        PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
            .join("Pixel Files")
            .join("preferences.txt")
    }
    pub fn load() -> Self {
        let mut p = Self::default();
        if let Ok(s) = fs::read_to_string(Self::path()) {
            for line in s.lines() {
                match line {
                    "dark" => p.dark = true,
                    "separate" => p.separate = true,
                    "shortcut" => p.shortcut = true,
                    "grid" => p.grid = true,
                    "hidden" => p.hidden = true,
                    _ => {
                        if let Some(v) = line.strip_prefix("view=") {
                            for ((field, max), raw) in p
                                .view
                                .iter_mut()
                                .zip([2u8, 2, 1, 2, 4, 1, 1, 1, 2, 1])
                                .zip(v.split(','))
                            {
                                *field = raw.parse::<u8>().unwrap_or_default().min(max);
                            }
                        } else if let Some(f) = line.strip_prefix("pin=") {
                            let path = PathBuf::from(f);
                            if path.is_absolute() && !p.favorites.contains(&path) {
                                p.favorites.push(path);
                            }
                        }
                    }
                }
            }
        }
        p
    }
    pub fn save(&self) -> std::io::Result<()> {
        let p = Self::path();
        fs::create_dir_all(p.parent().unwrap())?;
        let mut text = "Pixel Files 1\n".to_string();
        for (enabled, k) in [
            (self.dark, "dark"),
            (self.separate, "separate"),
            (self.shortcut, "shortcut"),
            (self.grid, "grid"),
            (self.hidden, "hidden"),
        ] {
            if enabled {
                text += k;
                text += "\n";
            }
        }
        text += &format!(
            "view={}\n",
            self.view
                .iter()
                .map(|i| i.to_string())
                .collect::<Vec<_>>()
                .join(",")
        );
        for f in &self.favorites {
            text += "pin=";
            text += &f.to_string_lossy();
            text += "\n";
        }
        let tmp = p.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp, text)?;
        fs::rename(tmp, p)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sizes() {
        assert_eq!(size(456), "456 Б");
        assert_eq!(size(1536), "1,5 КБ");
    }
    #[test]
    fn cancelled() {
        let r = Readers::new(0);
        let n = r.submit("missing".into(), Sort::Name, false, false);
        r.cancel();
        assert_ne!(r.epoch.load(Relaxed), n);
    }
    #[test]
    fn folders_first() {
        let f = |s: &str, dir, n| File {
            os: s.into(),
            name: s.into(),
            lower: s.to_lowercase(),
            bytes: n,
            dir,
            link: false,
            stamp: n,
        };
        let mut entries = [f("b", false, 50), f("я", true, 0), f("а", false, 40)];
        order(&mut entries, Sort::Size, true);
        assert_eq!(entries[0].name, "я");
        assert_eq!(entries[1].name, "b");
        order(&mut entries, Sort::Date, false);
        assert_eq!(entries[1].bytes, 40);
    }
}
