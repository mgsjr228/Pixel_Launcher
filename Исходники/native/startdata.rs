//! Personal layout and local recommendations. Never write to the Windows Start layout.
use crate::{
    config::{self, Config},
    update::profile,
};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc, Arc,
    },
};
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Group {
    pub name: String,
    pub ids: Vec<String>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Book {
    /// Unknown/newer or unreadable formats must not be replaced by the
    /// initial catalog refresh. A missing file is a normal first launch.
    read_only: bool,
    pub pins: Vec<String>,
    pub groups: HashMap<String, Group>,
    pub launches: Vec<(String, u32)>,
    pub known: Vec<String>,
    pub added: Vec<String>,
    pub hidden: Vec<String>,
}
pub fn safe(id: &str) -> bool {
    !id.is_empty() && id.len() < 32768 && !id.chars().any(char::is_control)
}
pub fn resource(id: &str) -> bool {
    id.starts_with("doc|") || id.starts_with("web|") || id.starts_with("dir|")
}
pub fn name(id: &str) -> String {
    if let Some(s) = id.strip_prefix("web|") {
        return s.split('/').nth(2).unwrap_or(s).to_string();
    }
    let path = id.split_once('|').map_or(id, |(_, p)| p);
    Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(path)
        .into()
}
pub fn web(s: &str) -> bool {
    (s.starts_with("https://") || s.starts_with("http://"))
        && s.split('/')
            .nth(2)
            .is_some_and(|v| !v.is_empty() && !v.contains('@'))
        && !s.contains(['"', '\\'])
        && !s.chars().any(|c| c.is_control() || c.is_whitespace())
}
impl Book {
    pub fn load(c: &Config) -> Self {
        let path = profile().join("Pixel.Start");
        Self::load_path(c, &path)
    }
    fn load_path(c: &Config, path: &Path) -> Self {
        let data = fs::read_to_string(path);
        let missing = matches!(&data,Err(e) if e.kind()==std::io::ErrorKind::NotFound);
        let mut b = data
            .ok()
            .and_then(|s| Self::parse(s.trim_start_matches('\u{feff}')))
            .unwrap_or_else(|| Self {
                read_only: !missing,
                pins: c
                    .pins
                    .iter()
                    .filter(|k| !crate::catalog::builtin(k))
                    .cloned()
                    .collect(),
                ..Default::default()
            });
        if !c.on("StartHistory") {
            b.launches.clear();
        }
        b
    }
    pub fn persist(&self) -> std::io::Result<()> {
        self.save_path(&profile().join("Pixel.Start"))
    }
    fn save_path(&self, path: &Path) -> std::io::Result<()> {
        if self.read_only {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        config::write(path, self.encode().as_bytes())
    }
    fn encode(&self) -> String {
        let mut s = String::from("Pixel Start 1\n");
        for id in &self.pins {
            if let Some(g) = self.groups.get(id) {
                s.push_str(&format!("g\t{id}\t{}\t{}\n", g.name, g.ids.join("\t")));
            } else if safe(id) {
                s.push_str(&format!("p\t{id}\n"));
            }
        }
        for (id, n) in &self.launches {
            if safe(id) {
                s.push_str(&format!("u\t{n}\t{id}\n"));
            }
        }
        for (tag, list) in [("k", &self.known), ("n", &self.added), ("h", &self.hidden)] {
            for id in list {
                if safe(id) {
                    s.push_str(&format!("{tag}\t{id}\n"));
                }
            }
        }
        s
    }
    fn parse(s: &str) -> Option<Self> {
        let mut lines = s.lines();
        if lines.next() != Some("Pixel Start 1") {
            return None;
        }
        let mut b = Self::default();
        let mut taken = HashSet::new();
        for l in lines {
            let tokens = l.split('\t').collect::<Vec<_>>();
            if !tokens.iter().all(|v| safe(v)) {
                continue;
            }
            match tokens.as_slice() {
                ["p", id] if !id.starts_with("group|") && taken.insert(*id) => {
                    b.pins.push(id.to_string())
                }
                ["g", id, title, rest @ ..]
                    if id.starts_with("group|") && !rest.is_empty() && taken.insert(*id) =>
                {
                    let ids: Vec<String> = rest
                        .iter()
                        .copied()
                        .filter(|v| !v.starts_with("group|") && taken.insert(*v))
                        .map(str::to_owned)
                        .collect();
                    if !ids.is_empty() {
                        b.pins.push(id.to_string());
                        b.groups.insert(
                            id.to_string(),
                            Group {
                                name: title.to_string(),
                                ids,
                            },
                        );
                    }
                }
                ["u", n, id] if b.launches.len() < 100 => {
                    b.launches.push((id.to_string(), n.parse().unwrap_or(1)))
                }
                ["k", id] => b.known.push(id.to_string()),
                ["n", id] => b.added.push(id.to_string()),
                ["h", id] => b.hidden.push(id.to_string()),
                _ => {}
            }
        }
        Some(b)
    }
    pub fn touch(&mut self, id: &str) {
        if !safe(id) || resource(id) || id.starts_with("group|") {
            return;
        }
        let n = self
            .launches
            .iter()
            .position(|p| p.0 == id)
            .map(|i| self.launches.remove(i).1)
            .unwrap_or(0);
        self.launches.insert(0, (id.into(), n.saturating_add(1)));
        self.launches.truncate(100);
    }
    pub fn catalog(&mut self, list: &[String], enabled: bool) -> bool {
        if !enabled {
            let dirty = !self.added.is_empty() || !self.known.is_empty();
            self.added.clear();
            self.known.clear();
            return dirty;
        }
        if list.len() < 2 || list == self.known {
            return false;
        }
        if !self.known.is_empty() {
            let old: HashSet<_> = self.known.iter().collect();
            let mut v: Vec<_> = list.iter().filter(|s| !old.contains(s)).cloned().collect();
            v.extend(self.added.iter().filter(|id| list.contains(id)).cloned());
            v.truncate(10);
            self.added = v;
        }
        self.known = list.to_vec();
        true
    }
    pub fn owner(&self, id: &str) -> Option<String> {
        self.groups
            .iter()
            .find_map(|(k, g)| g.ids.iter().any(|v| v == id).then(|| k.clone()))
    }
    pub fn pinned(&self, id: &str) -> bool {
        self.pins.iter().any(|p| p == id) || self.owner(id).is_some()
    }
    pub fn flat(&self) -> Vec<String> {
        let mut out = Vec::new();
        for id in &self.pins {
            if let Some(g) = self.groups.get(id) {
                out.extend(g.ids.iter().cloned())
            } else {
                out.push(id.clone())
            }
        }
        out
    }
    fn take(&mut self, id: &str) {
        self.pins.retain(|p| p != id);
        if let Some(k) = self.owner(id) {
            let g = self.groups.get_mut(&k).unwrap();
            g.ids.retain(|x| x != id);
            if g.ids.is_empty() {
                self.groups.remove(&k);
                self.pins.retain(|p| p != &k);
            }
        }
    }
    pub fn toggle(&mut self, id: &str) {
        if !safe(id) || self.groups.contains_key(id) {
            return;
        }
        if self.pinned(id) {
            self.take(id)
        } else {
            self.pins.push(id.into())
        }
    }
    pub fn first(&mut self, id: &str) {
        if safe(id) {
            self.take(id);
            self.pins.insert(0, id.into());
        }
    }
    pub fn ungroup(&mut self, k: &str) {
        if let Some(g) = self.groups.remove(k) {
            if let Some(i) = self.pins.iter().position(|x| x == k) {
                self.pins.splice(i..=i, g.ids);
            }
        }
    }
    pub fn drop_at(&mut self, from: &str, to: &str, join: bool, after: bool) {
        if from == to || !safe(from) || !safe(to) || !self.pinned(to) {
            return;
        }
        if let Some(k) = self.owner(to) {
            if self.groups.contains_key(from) {
                return;
            }
            self.take(from);
            let g = self.groups.get_mut(&k).unwrap();
            let i = g.ids.iter().position(|v| v == to).unwrap();
            g.ids.insert(i + after as usize, from.into());
            return;
        }
        self.take(from);
        let Some(i) = self.pins.iter().position(|v| v == to) else {
            return;
        };
        if join && !self.groups.contains_key(from) {
            if let Some(g) = self.groups.get_mut(to) {
                g.ids.push(from.into());
                return;
            }
            let mut next = 1;
            while self.groups.contains_key(&format!("group|{next}")) {
                next += 1;
            }
            let k = format!("group|{next}");
            self.pins[i] = k.clone();
            self.groups.insert(
                k,
                Group {
                    name: "Новая папка".into(),
                    ids: vec![to.into(), from.into()],
                },
            );
        } else {
            self.pins.insert(i + after as usize, from.into());
        }
    }
}
pub fn category(s: &str) -> &'static str {
    let s = s.to_lowercase();
    for (name,parts) in [
        ("Общение","telegram|discord|zoom|teams|whatsapp|skype|почта|mail|slack|signal|viber"),
        ("Интернет","edge|browser|chrome|firefox|браузер|opera|vivaldi|brave|vpn"),
        ("Игры","euro truck|miami|detroit|rockstar|grand theft|launcher|minecraft|gta |steam|xbox|games|game |игр|minecraft|counter-strike|dota|riot |battle.net|roblox"),
        ("Фото и видео","фото|камер|video|media|vlc|obs |paint|photoshop|blender|кино|premiere|lightroom|clipchamp|видео"),
        ("Музыка","fl studio|fl cloud|music|музык|spotify|itunes|sound|audio"),
        ("Работа и учёба","claude|grok|pdf|word|excel|powerpoint|power point|office|notion|onenote|блокнот|outlook|заметк|калькулятор|chatgpt|календарь"),
        ("Разработка","stack builder|postgres|pgadmin|unity|studio|rust|git|python|powershell|terminal|терминал|developer|dev home|java|codex|docker"),
        ("Утилиты","argus|island|overlay|afterburner|проводник|служб|панель|систем|windows|настройк|безопасност|параметры|defender|диспетчер|pixel files")
    ] { if parts.split('|').any(|p|s.contains(p)){return name;} }
    "Другие приложения"
}
pub fn escape(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
pub const PLACES: [(&str, &str, u32); 6] = [
    ("Рабочий стол", "StartDesk", 0xe770),
    ("Загрузки", "StartDownloads", 0xe896),
    ("Документы", "StartDocs", 0xe8a5),
    ("Изображения", "StartPictures", 0xe91b),
    ("Музыка", "StartMusic", 0xe8d6),
    ("Видео", "StartVideos", 0xe8b2),
];
pub const SETTINGS: &[(&str, &str, &str, u32)] = &[
    ("Параметры Windows", "", "настройки система", 0xe713),
    (
        "Экран",
        "display",
        "дисплей масштаб яркость разрешение",
        0xe7f4,
    ),
    (
        "Звук",
        "sound",
        "микшер громкость микрофон динамики",
        0xe767,
    ),
    ("Wi-Fi", "network-wifi", "интернет сеть вайфай", 0xe701),
    ("Bluetooth", "bluetooth", "блютуз устройства", 0xe702),
    (
        "Обновление Windows",
        "windowsupdate",
        "апдейты центр",
        0xe895,
    ),
    (
        "Приложения",
        "appsfeatures",
        "установка удаление программы",
        0xe71d,
    ),
    (
        "Персонализация",
        "personalization",
        "темы фон обои оформление",
        0xe790,
    ),
    ("Цвета", "colors", "тёмная тема светлая", 0xe2b1),
    ("Питание", "powersleep", "спящий режим батарея", 0xe7e8),
    (
        "Сведения о системе",
        "about",
        "компьютер память характеристики",
        0xe946,
    ),
    ("Время и язык", "dateandtime", "дата часы", 0xe823),
    ("Клавиатура", "typing", "ввод раскладка", 0xe765),
    ("Мышь", "mousetouchpad", "курсор", 0xe962),
    ("Учётная запись", "yourinfo", "пользователь профиль", 0xe77b),
    ("Параметры входа", "signinoptions", "пароль pin", 0xe72e),
    (
        "Сеть и Интернет",
        "network-status",
        "подключение ethernet",
        0xe774,
    ),
    ("Диски и память", "storagesense", "хранилище место", 0xeeda),
    ("Автозагрузка", "startupapps", "запуск", 0xe7c1),
    ("Принтеры", "printers", "сканеры печать", 0xe749),
    ("Уведомления", "notifications", "баннеры", 0xea8f),
    (
        "Безопасность Windows",
        "windowsdefender",
        "антивирус",
        0xe72e,
    ),
    ("Конфиденциальность", "privacy", "разрешения", 0xe72e),
    (
        "Специальные возможности",
        "easeofaccess",
        "доступность",
        0xe776,
    ),
    ("Камера", "privacy-webcam", "доступ", 0xe722),
    ("Язык и регион", "regionlanguage", "клавиатура", 0xe774),
    ("Панель задач Windows", "taskbar", "трей", 0xe7f4),
    (
        "Параметры поиска",
        "search-permissions",
        "история поиска",
        0xe721,
    ),
];
fn recent_files() -> Vec<String> {
    use std::os::windows::ffi::OsStringExt;
    use windows::{
        core::{GUID, PCWSTR},
        Win32::{System::Com::CoTaskMemFree, UI::Shell::*},
    };
    let mut out = Vec::new();
    unsafe {
        let Ok(p) = SHGetKnownFolderPath(&FOLDERID_Recent, KF_FLAG_DONT_VERIFY, None) else {
            return out;
        };
        let dir = PathBuf::from(std::ffi::OsString::from_wide(p.as_wide()));
        CoTaskMemFree(Some(p.0.cast()));
        let mut links: Vec<_> = fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .take(4096)
            .filter(|v| {
                v.path()
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("lnk"))
            })
            .filter_map(|v| Some((v.metadata().ok()?.modified().ok()?, v.path())))
            .collect();
        links.sort_unstable_by(|a, b| b.0.cmp(&a.0));
        let key = PropertiesSystem::PROPERTYKEY {
            fmtid: GUID::from_u128(0xb9b4b3fc_2b51_4a42_b5d8_324146afcf25),
            pid: 2,
        };
        for (_, path) in links.into_iter().take(75) {
            let Ok(link) = SHCreateItemFromParsingName::<_, _, IShellItem2>(
                PCWSTR(crate::wide(&path.to_string_lossy()).as_ptr()),
                None,
            ) else {
                continue;
            };
            let Ok(v) = link.GetString(&key) else {
                continue;
            };
            let file = v.to_string().unwrap_or_default();
            CoTaskMemFree(Some(v.0.cast()));
            let p = Path::new(&file);
            if !local(p)
                || !p.is_file()
                || matches!(
                    p.extension()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_lowercase()
                        .as_str(),
                    "exe"
                        | "lnk"
                        | "cmd"
                        | "bat"
                        | "url"
                        | "ps1"
                        | "com"
                        | "msi"
                        | "scr"
                        | "vbs"
                        | "js"
                )
            {
                continue;
            }
            let id = format!("doc|{file}");
            if safe(&id) && !out.contains(&id) {
                out.push(id);
            }
            if out.len() == 24 {
                break;
            }
        }
    }
    out
}
fn local(path: &Path) -> bool {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetDriveTypeW(root: *const u16) -> u32;
    }
    let p = path.to_string_lossy();
    let s = p.as_bytes();
    if s.len() < 3 || s[1] != b':' || !s[0].is_ascii_alphabetic() || !path.is_absolute() {
        return false;
    }
    unsafe { GetDriveTypeW(crate::wide(&p[..3]).as_ptr()) == 3 }
}
fn named(query: &str, places: &[PathBuf], stop: impl Fn() -> bool) -> Vec<String> {
    use std::os::windows::fs::MetadataExt;
    let mut out = Vec::new();
    let q = query.to_lowercase();
    if q.chars().count() < 2 {
        return out;
    }
    for p in places {
        if stop() {
            break;
        }
        if !local(p) {
            continue;
        }
        let Ok(rd) = fs::read_dir(p) else { continue };
        for item in rd.flatten().take(3000) {
            if stop() || out.len() >= 48 {
                return out;
            }
            if !item
                .file_name()
                .to_string_lossy()
                .to_lowercase()
                .contains(&q)
            {
                continue;
            }
            let Ok(m) = item.metadata() else { continue };
            if m.file_attributes() & 6 != 0 {
                continue;
            }
            let kind = if m.is_dir() { "dir" } else { "doc" };
            let id = format!("{kind}|{}", item.path().display());
            if safe(&id) && !out.contains(&id) {
                out.push(id);
            }
        }
    }
    out
}
pub struct Search {
    tx: mpsc::Sender<(u64, String, Vec<PathBuf>, bool)>,
    rx: mpsc::Receiver<(u64, Vec<String>, Option<Vec<String>>)>,
    seq: Arc<AtomicU64>,
}
impl Search {
    pub fn new() -> Self {
        let (tx, jobs) = mpsc::channel::<(u64, String, Vec<PathBuf>, bool)>();
        let (results, rx) = mpsc::channel();
        let seq = Arc::new(AtomicU64::new(0));
        let current = seq.clone();
        std::thread::spawn(move || {
            unsafe {
                crate::platform::RoInitialize(0);
            }
            while let Ok((id, q, paths, recent)) = jobs.recv() {
                let stale = || current.load(Ordering::Relaxed) != id;
                if stale() {
                    continue;
                }
                if !q.is_empty() {
                    std::thread::sleep(std::time::Duration::from_millis(95));
                }
                if stale() {
                    continue;
                }
                let files = named(&q, &paths, stale);
                let docs = if !stale() && recent {
                    Some(recent_files())
                } else {
                    None
                };
                if !stale() && results.send((id, files, docs)).is_err() {
                    break;
                }
            }
        });
        Self { tx, rx, seq }
    }
    pub fn submit(&self, q: String, paths: Vec<PathBuf>, recent: bool) {
        let id = self.seq.fetch_add(1, Ordering::Relaxed) + 1;
        if !paths.is_empty() || recent {
            let _ = self.tx.send((id, q, paths, recent));
        }
    }
    pub fn ready(&self) -> Option<(Vec<String>, Option<Vec<String>>)> {
        self.rx
            .try_iter()
            .find(|v| v.0 == self.seq.load(Ordering::Relaxed))
            .map(|(_, f, r)| (f, r))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unknown_start_book_is_preserved_and_missing_is_writable() {
        let root = std::env::temp_dir().join(format!(
            "Pixel-book-{}-{}",
            std::process::id(),
            crate::platform::time()
        ));
        fs::create_dir(&root).unwrap();
        let path = root.join("Pixel.Start");
        let c = Config::default();
        let mut book = Book::load_path(&c, &path);
        book.pins = vec!["one".into(), "три".into()];
        book.save_path(&path).unwrap();
        assert_eq!(Book::load_path(&c, &path), book);
        for bytes in [b"Pixel Start 2\nfuture".as_slice(), b"\xFF\xFE", b""] {
            fs::write(&path, bytes).unwrap();
            let mut loaded = Book::load_path(&c, &path);
            loaded.catalog(&["abc".into()], true);
            assert!(loaded.save_path(&path).is_err());
            assert_eq!(fs::read(&path).unwrap(), bytes);
        }
        fs::remove_file(path).unwrap();
        fs::remove_dir(root).unwrap();
    }
    #[test]
    fn pins_groups_and_order() {
        let mut b = Book::default();
        for id in ["one", "two", "три", "четыре"] {
            b.toggle(id)
        }
        b.drop_at("two", "one", true, false);
        b.drop_at("три", "group|1", true, false);
        b.drop_at("три", "one", false, false);
        assert_eq!(b.flat(), ["три", "one", "two", "четыре"]);
        b.first("two");
        b.ungroup("group|1");
        assert_eq!(b.pins, ["two", "три", "one", "четыре"]);
        b.drop_at("one", "two", false, false);
        b.toggle("три");
        assert_eq!(b.pins, ["one", "two", "четыре"]);
        b.drop_at("one", "two", true, false);
        b.touch("two");
        b.touch("two");
        b.touch("one");
        assert_eq!(Book::parse(&b.encode()), Some(b));
    }
    #[test]
    fn additions_not_initial_apps() {
        let mut b = Book::default();
        let mut v = vec!["1".into(), "2".into()];
        b.catalog(&v, true);
        assert!(b.added.is_empty());
        v.push("3".into());
        b.catalog(&v, true);
        assert_eq!(b.added, ["3"]);
        b.catalog(&v, false);
        assert!(b.known.is_empty() && b.added.is_empty());
    }
    #[test]
    fn only_regular_web_links() {
        assert!(web("https://example.org/article"));
        assert!(!web("file:///C:/x"));
        assert!(!web("javascript:1"));
        assert!(!web("https://user@host/"));
        assert_eq!(escape("a &b"), "a%20%26b");
    }
}
#[cfg(test)]
mod lookup_checks {
    use super::*;
    #[test]
    fn cancellation_shallow_search_and_unicode() {
        let dir = std::env::temp_dir().join(format!(
            "Pixel_Start_{}_{}",
            std::process::id(),
            crate::platform::time()
        ));
        fs::create_dir(&dir).unwrap();
        let folder = dir.join("Образцы");
        fs::create_dir(&folder).unwrap();
        let a = dir.join("апрель.txt");
        let b = folder.join("апрель2.txt");
        fs::File::create_new(&a).unwrap();
        fs::File::create_new(&b).unwrap();
        let roots = vec![dir.clone()];
        assert_eq!(
            named("АПР", &roots, || false),
            [format!("doc|{}", a.display())]
        );
        assert_eq!(
            named("ОБРАЗ", &roots, || false),
            [format!("dir|{}", folder.display())]
        );
        assert!(named("апр", &roots, || true).is_empty());
        assert!(named("а", &roots, || false).is_empty());
        fs::remove_file(a).unwrap();
        fs::remove_file(b).unwrap();
        fs::remove_dir(folder).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
