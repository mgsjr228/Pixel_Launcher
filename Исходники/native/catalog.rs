use super::{paint::*, platform::*, tasks, wide};
use std::{cell::RefCell, collections::HashMap};
use windows::{
    core::{w, Interface, GUID, PCWSTR, PWSTR},
    Win32::{Foundation::SIZE, System::Com::*, UI::Shell::*},
};
#[derive(Clone, Default, PartialEq)]
pub struct Win {
    pub h: H,
    pub pid: u32,
    pub title: String,
}
impl Win {
    pub fn call(&self, op: i32, fg: H) -> bool {
        unsafe { tasks::action(op, self.h, self.pid, fg) != 0 }
    }
}
#[derive(Default)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub target: String,
    pub launch: String,
    pub windows: Vec<Win>,
}
impl Entry {
    pub fn new(id: &str, name: &str, target: &str, launch: &str) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            target: target.into(),
            launch: launch.into(),
            windows: vec![],
        }
    }
    pub fn placeholder(id: &str) -> Self {
        let path = id.strip_prefix("dir|").unwrap_or(id);
        let name = std::path::Path::new(path)
            .file_stem()
            .and_then(|x| x.to_str())
            .unwrap_or(path);
        let launch = if std::path::Path::new(path).is_absolute() {
            path.into()
        } else {
            format!("shell:AppsFolder\\{id}")
        };
        Self::new(id, name, path, &launch)
    }
}
unsafe fn string(v: windows::core::Result<PWSTR>) -> String {
    if let Ok(p) = v {
        if !p.is_null() {
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0.cast()));
            return s;
        }
    }
    String::new()
}
pub fn enumerate() -> Vec<Entry> {
    let mut result = vec![];
    unsafe {
        let _ = RoInitialize(0);
        if let Ok(folder) =
            SHCreateItemFromParsingName::<_, _, IShellItem>(w!("shell:AppsFolder"), None)
        {
            if let Ok(items) = folder.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) {
                loop {
                    let mut next = [None];
                    let mut n = 0;
                    if items.Next(&mut next, Some(&mut n)).is_err() || n == 0 {
                        break;
                    }
                    let Some(item) = next[0].take() else {
                        break;
                    };
                    let name = string(item.GetDisplayName(SIGDN_NORMALDISPLAY));
                    let mut id = string(item.GetDisplayName(SIGDN_PARENTRELATIVEPARSING));
                    if let Some((_, tail)) = id.split_once("}\\") {
                        if id.starts_with("::") {
                            id = tail.to_owned();
                        }
                    }
                    if name.is_empty() || id.is_empty() || id.contains(['\r', '\n', '"']) {
                        continue;
                    }
                    let mut target = String::new();
                    if let Ok(i) = item.cast::<IShellItem2>() {
                        target = string(i.GetString(&PropertiesSystem::PROPERTYKEY {
                            fmtid: GUID::from_u128(0xb9b4b3fc_2b51_4a42_b5d8_324146afcf25),
                            pid: 2,
                        }));
                    }
                    if id != "Microsoft.Windows.Explorer" {
                        result.push(Entry::new(
                            &id,
                            &name,
                            &target,
                            &format!("shell:AppsFolder\\{id}"),
                        ));
                    }
                }
            }
        }
    }
    let path = format!(
        "{}\\explorer.exe",
        std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into())
    );
    result.push(Entry::new(
        "Microsoft.Windows.Explorer",
        "Проводник",
        &path,
        &path,
    ));
    result.push(crate::suite::entry());
    result.sort_by_key(|e| e.name.to_lowercase());
    result
}
#[link(name = "gdi32")]
extern "system" {
    fn GetDIBits(
        dc: H,
        img: H,
        first: u32,
        n: u32,
        bytes: *mut u8,
        info: *mut i32,
        mode: u32,
    ) -> i32;
    fn GetObjectW(h: H, size: i32, buf: *mut i32) -> i32;
    fn DeleteObject(h: H) -> i32;
}
pub fn icon(path: &str, dc: H) -> Option<Image> {
    unsafe {
        let it: IShellItemImageFactory =
            SHCreateItemFromParsingName(PCWSTR(wide(path).as_ptr()), None).ok()?;
        let img = it.GetImage(SIZE { cx: 64, cy: 64 }, SIIGBF(5)).ok()?.0 as H;
        let mut hdr = [0i32; 12];
        GetObjectW(img, 32, hdr.as_mut_ptr());
        let (w, h) = (hdr[1], hdr[2]);
        let mut out = None;
        if (1..=1024).contains(&w) && (1..=1024).contains(&h) {
            let mut data = vec![0u8; (w * h * 4) as usize];
            let mut info = [0i32; 11];
            info[..4].copy_from_slice(&[40, w, -h, 0x200001]);
            if GetDIBits(
                dc,
                img,
                0,
                h as u32,
                data.as_mut_ptr(),
                info.as_mut_ptr(),
                0,
            ) != 0
                && data.chunks_exact(4).any(|b| b[3] > 0)
            {
                out = Image::pixels(w, h, &mut data);
            }
        }
        DeleteObject(img);
        out
    }
}
thread_local! {static FOUND:RefCell<Vec<Win>>=const{RefCell::new(Vec::new())};}
unsafe extern "system" fn collect(h: H, pid: u32, title: *const u16) {
    let title = PCWSTR(title).to_string().unwrap_or_default();
    FOUND.with_borrow_mut(|v| v.push(Win { h, pid, title }));
}
#[derive(Default)]
pub struct Apps {
    pub entries: HashMap<String, Entry>,
    pub catalog: Vec<String>,
    pub running: Vec<String>,
    pub fg: H,
    cache: HashMap<H, (u32, String)>,
    icons: HashMap<String, Option<Image>>,
}
impl Apps {
    pub fn add(&mut self, items: Vec<Entry>) {
        self.cache.clear();
        self.icons.clear();
        self.catalog.clear();
        for e in items {
            if !self.catalog.contains(&e.id) {
                self.catalog.push(e.id.clone());
                self.entries.insert(e.id.clone(), e);
            }
        }
    }
    pub fn ensure(&mut self, id: &str) {
        if !self.entries.contains_key(id) {
            self.entries.insert(id.into(), Entry::placeholder(id));
        }
    }
    pub fn search(&self, query: &str, pins: &[String], first: bool) -> Vec<String> {
        let q = query.trim().to_lowercase();
        let mut items: Vec<_> = self
            .catalog
            .iter()
            .filter(|id| {
                self.entries[*id].name.to_lowercase().contains(&q) || id.to_lowercase().contains(&q)
            })
            .cloned()
            .collect();
        items.sort_by_key(|id| {
            (
                !self.entries[id].name.to_lowercase().starts_with(&q),
                if first {
                    pins.iter().position(|p| p == id).unwrap_or(usize::MAX)
                } else {
                    0
                },
            )
        });
        items
    }
    fn identify(&mut self, w: &Win) -> String {
        if class(w.h).starts_with("PixelFiles.Window.") {
            self.entries
                .entry(crate::suite::FILES.into())
                .or_insert_with(crate::suite::entry);
            return crate::suite::FILES.into();
        }
        let (path, model) = info(w.pid);
        if self.entries.contains_key(&model) {
            return model;
        }
        let base = path.rsplit('\\').next().unwrap_or("").to_lowercase();
        let prefix = match base.as_str() {
            "explorer.exe" => "Microsoft.Windows.Explorer",
            "chrome.exe" => "Chrome",
            "msedge.exe" => "MSEdge",
            "notepad.exe" => "Microsoft.WindowsNotepad_",
            "mspaint.exe" => "Microsoft.Paint_",
            "calculator.exe" | "calculatorapp.exe" => "Microsoft.WindowsCalculator_",
            "spotify.exe" => "SpotifyAB.",
            "systemsettings.exe" => "windows.immersivecontrolpanel",
            _ => "",
        };
        if !prefix.is_empty() {
            if let Some(key) = self.catalog.iter().find(|id| id.starts_with(prefix)) {
                return key.clone();
            }
        }
        if !path.is_empty() {
            if let Some(entry) = self
                .entries
                .values()
                .find(|e| e.target.eq_ignore_ascii_case(&path))
            {
                return entry.id.clone();
            }
        }
        if path.is_empty() || base == "applicationframehost.exe" {
            if let Some(id) = self
                .catalog
                .iter()
                .find(|id| id.contains('!') && w.title.ends_with(&self.entries[*id].name))
            {
                return id.clone();
            }
            let id = format!("window:{}", w.pid);
            self.entries
                .entry(id.clone())
                .or_insert_with(|| Entry::new(&id, &w.title, "", ""));
            return id;
        }
        self.ensure(&path);
        path
    }
    pub fn scan(&mut self) -> bool {
        let old = self
            .running
            .iter()
            .flat_map(|k| self.entries[k].windows.clone())
            .collect::<Vec<_>>();
        let last = self.fg;
        let fg = foreground();
        if fg != 0 && pid(fg) != std::process::id() {
            self.fg = fg;
        }
        for k in &self.running {
            if let Some(e) = self.entries.get_mut(k) {
                e.windows.clear();
            }
        }
        unsafe {
            tasks::scan(collect);
        }
        let found = FOUND.with_borrow_mut(std::mem::take);
        self.cache.retain(|h, _| found.iter().any(|w| w.h == *h));
        for w in found {
            let id = if let Some((_, id)) = self.cache.get(&w.h).filter(|(p, _)| *p == w.pid) {
                id.clone()
            } else {
                let key = self.identify(&w);
                self.cache.insert(w.h, (w.pid, key.clone()));
                key
            };
            self.entries.get_mut(&id).unwrap().windows.push(w);
            if !self.running.contains(&id) {
                self.running.push(id);
            }
        }
        self.running.retain(|k| !self.entries[k].windows.is_empty());
        last != self.fg
            || old
                != self
                    .running
                    .iter()
                    .flat_map(|k| self.entries[k].windows.clone())
                    .collect::<Vec<_>>()
    }
    pub fn maximized(&self, m: Monitor) -> bool {
        self.running
            .iter()
            .flat_map(|id| self.entries[id].windows.iter())
            .any(|w| {
                if iconic(w.h) {
                    return false;
                }
                let r = bounds(w.h);
                let a = m.work;
                m.bounds.has(r.l + r.w() / 2, r.t + r.h() / 2)
                    && (unsafe { IsZoomed(w.h) != 0 }
                        || r.l <= a.l + 1 && r.t <= a.t + 1 && r.r >= a.r - 1 && r.b >= a.b - 1)
            })
    }
    pub fn bubble(
        &mut self,
        c: &mut Canvas,
        t: Palette,
        id: &str,
        x: i32,
        y: i32,
        d: i32,
        style: i32,
    ) {
        let Some(e) = self.entries.get(id) else {
            return;
        };
        if id == crate::suite::FILES {
            c.circle(x as f32, y as f32, d as f32 / 2., t.ac);
            // Filled tab and inset line distinguish our file manager from Explorer.
            let k = (d * 56 / 100).max(12);
            let left = x - k / 2;
            let top = y - k * 32 / 100;
            c.card(left, top - k / 10, k / 2, k * 42 / 100, k / 8, t.ink);
            c.card(left, top + k / 20, k, k * 70 / 100, k / 7, t.ink);
            c.card(
                left + k / 10,
                top + k / 5,
                k * 8 / 10,
                (k / 11).max(1),
                1,
                t.ac,
            );
            c.circle(
                (left + k * 76 / 100) as f32,
                (top + k * 51 / 100) as f32,
                k as f32 * 0.087,
                t.ac,
            );
            return;
        }
        let color = t.circles[legacy_hash(id) % 5];
        let s = d as f32;
        if style != 2 {
            c.circle(x as f32, y as f32, s / 2., color);
        }
        if style == 0 {
            let glyph = if id == "Microsoft.Windows.Explorer" || id.starts_with("dir|") {
                0xe8b7
            } else if id.starts_with("Microsoft.WindowsNotepad_") {
                0xe70b
            } else if id.starts_with("Microsoft.Paint_") {
                0xe790
            } else if id.starts_with("Microsoft.WindowsCalculator_") {
                0xe8ef
            } else {
                0
            };
            if glyph != 0 {
                c.glyph(glyph, x, y, (s * 0.56).round() as i32, t.ink);
                return;
            }
            if id == "Chrome" || id.starts_with("SpotifyAB.") {
                let a = x as f32;
                let b = y as f32;
                let k = s * 0.63 / 32.;
                c.circle(a, b, 16. * k, t.ink);
                if id == "Chrome" {
                    for j in 0..3 {
                        let r = j as f32 * std::f32::consts::TAU / 3.;
                        let u = a + r.sin() * k * 6.5;
                        let v = b - r.cos() * k * 6.5;
                        c.line(
                            u,
                            v,
                            u + 15. * r.cos() * k,
                            v + 15. * r.sin() * k,
                            1.8 * k,
                            color,
                        );
                    }
                    c.circle(a, b, 7.5 * k, color);
                    c.circle(a, b, 5.5 * k, t.ink);
                } else {
                    for j in 0..3 {
                        let mut prev = None;
                        for i in 0..=16 {
                            let f = i as f32 / 16.;
                            let u = a + (10. - j as f32) * (2. * f - 1.) * k;
                            let v = b + (j as f32 * 5. - 5. + 2. * f - 8. * f * (1. - f)) * k;
                            if let Some((l, t)) = prev {
                                c.line(l, t, u, v, 2.4 * k, color);
                            }
                            prev = Some((u, v));
                        }
                    }
                }
                return;
            }
        }
        let image = self
            .icons
            .entry(id.into())
            .or_insert_with(|| icon(&e.launch, c.dc).or_else(|| icon(&e.target, c.dc)));
        let dim = (s * [0.68, 0.72, 1.][style as usize]).round() as i32;
        if let Some(i) = image {
            let dim = if i.1 && dim >= 26 {
                c.card(x - dim / 2, y - dim / 2, dim, dim, dim / 2, 0xff4b3d57);
                (dim * 78 + 50) / 100
            } else {
                dim
            };
            c.image(i, x - dim / 2, y - dim / 2, dim, dim);
        } else {
            c.text(
                &e.name.chars().take(1).collect::<String>(),
                x - d / 2,
                y - d / 2,
                d,
                d,
                d / 2,
                t.ink,
                1,
                1,
            );
        }
    }
}
fn legacy_hash(id: &str) -> usize {
    let (mut a, mut b) = (5381i32, 5381i32);
    for (i, ch) in id.encode_utf16().enumerate() {
        let h = if i % 2 == 0 { &mut a } else { &mut b };
        *h = h.wrapping_mul(33) ^ ch as i32;
    }
    (a.wrapping_add(b.wrapping_mul(1566083941)) as usize) & 0x7fffffff
}
