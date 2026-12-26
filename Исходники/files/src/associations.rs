//! Only the two filesystem default verbs in HKCU. No changes to Folder, open,
//! DelegateExecute, CLSIDs, system files or shell startup. Restore is compare-and-swap.
use crate::wide;
use std::{
    env,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    ptr::null,
};
type H = isize;
const HKCU: H = 0x80000001u32 as i32 as H;
const TYPES: [&str; 2] = ["Directory", "Drive"];
const VERB: &str = "PixelFiles.Open";
const TITLE: &str = "Открыть в Pixel Files";
#[link(name = "advapi32")]
extern "system" {
    fn RegOpenKeyExW(root: H, path: *const u16, opt: u32, rights: u32, key: &mut H) -> i32;
    fn RegCreateKeyExW(
        root: H,
        path: *const u16,
        res: u32,
        class: H,
        opts: u32,
        rights: u32,
        security: H,
        key: &mut H,
        disp: &mut u32,
    ) -> i32;
    fn RegQueryValueExW(
        key: H,
        name: *const u16,
        res: H,
        ty: &mut u32,
        buf: *mut u8,
        len: &mut u32,
    ) -> i32;
    fn RegSetValueExW(key: H, name: *const u16, res: u32, ty: u32, buf: *const u8, len: u32)
        -> i32;
    fn RegDeleteValueW(key: H, name: *const u16) -> i32;
    fn RegDeleteKeyW(key: H, path: *const u16) -> i32;
    fn RegQueryInfoKeyW(
        key: H,
        class: H,
        len: H,
        r: H,
        sub: &mut u32,
        a: H,
        b: H,
        values: &mut u32,
        c: H,
        d: H,
        e: H,
        t: H,
    ) -> i32;
    fn RegCloseKey(k: H) -> i32;
}
#[link(name = "shell32")]
extern "system" {
    fn SHChangeNotify(event: i32, flags: u32, a: H, b: H);
}
struct Key(H);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            RegCloseKey(self.0);
        }
    }
}
type R<T> = io::Result<T>;
fn fail(s: &str) -> io::Error {
    io::Error::other(s)
}
fn ok(e: i32) -> R<()> {
    if e == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(e))
    }
}
fn key(path: &str, write: bool) -> R<Option<Key>> {
    let mut k = 0;
    unsafe {
        let r = RegOpenKeyExW(
            HKCU,
            wide(path).as_ptr(),
            0,
            if write { 3 } else { 1 },
            &mut k,
        );
        if matches!(r, 2 | 3) {
            return Ok(None);
        }
        ok(r)?;
        Ok(Some(Key(k)))
    }
}
trait Store {
    fn get(&self, path: &str) -> R<Option<Option<String>>>;
    fn put(&mut self, path: &str, value: Option<&str>) -> R<()>;
    fn trim(&mut self, path: &str) -> R<()>;
}
struct User;
impl Store for User {
    fn get(&self, path: &str) -> R<Option<Option<String>>> {
        let Some(k) = key(path, false)? else {
            return Ok(None);
        };
        let mut ty = 0;
        let mut buf = vec![0u16; 32768];
        let mut n = 65536;
        let err =
            unsafe { RegQueryValueExW(k.0, null(), 0, &mut ty, buf.as_mut_ptr().cast(), &mut n) };
        if err == 2 {
            return Ok(Some(None));
        }
        ok(err)?;
        if ty != 1 || n % 2 != 0 || n < 2 {
            return Err(fail("Нестандартный тип обработчика. Изменение отменено."));
        }
        buf.truncate(n as usize / 2);
        if buf.pop() != Some(0) || buf.contains(&0) {
            return Err(fail("Некорректное значение Windows"));
        }
        Ok(Some(Some(
            String::from_utf16(&buf).map_err(|_| fail("Некорректная строка Windows"))?,
        )))
    }
    fn put(&mut self, path: &str, value: Option<&str>) -> R<()> {
        unsafe {
            if let Some(s) = value {
                let mut raw = 0;
                ok(RegCreateKeyExW(
                    HKCU,
                    wide(path).as_ptr(),
                    0,
                    0,
                    0,
                    3,
                    0,
                    &mut raw,
                    &mut 0,
                ))?;
                let k = Key(raw);
                let s = wide(s);
                ok(RegSetValueExW(
                    k.0,
                    null(),
                    0,
                    1,
                    s.as_ptr().cast(),
                    (s.len() * 2) as u32,
                ))
            } else if let Some(k) = key(path, true)? {
                let e = RegDeleteValueW(k.0, wide("").as_ptr());
                if e == 2 {
                    Ok(())
                } else {
                    ok(e)
                }
            } else {
                Ok(())
            }
        }
    }
    fn trim(&mut self, path: &str) -> R<()> {
        if let Some(k) = key(path, false)? {
            let (mut sub, mut val) = (0, 0);
            unsafe {
                ok(RegQueryInfoKeyW(
                    k.0, 0, 0, 0, &mut sub, 0, 0, &mut val, 0, 0, 0, 0,
                ))?;
                if sub == 0 && val == 0 {
                    drop(k);
                    ok(RegDeleteKeyW(HKCU, wide(path).as_ptr()))?;
                }
            }
        }
        Ok(())
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
struct Before {
    class: bool,
    shell: bool,
    value: Option<String>,
}
fn paths(class: &str) -> [String; 4] {
    let a = format!(r"Software\Classes\{class}");
    let b = format!(r"{a}\shell");
    let c = format!(r"{b}\{VERB}");
    let d = format!(r"{c}\command");
    [a, b, c, d]
}
fn snapshot(s: &impl Store) -> R<Vec<Before>> {
    TYPES
        .iter()
        .map(|class| {
            let [a, b, c, _] = paths(class);
            if s.get(&c)?.is_some() {
                return Err(fail(
                    "Команда Pixel Files уже зарегистрирована. Сначала выполните восстановление.",
                ));
            }
            let v = s.get(&b)?;
            let x = Before {
                class: s.get(&a)?.is_some(),
                shell: v.is_some(),
                value: v.flatten(),
            };
            if x.value.as_ref().is_some_and(|v| {
                !matches!(v.to_lowercase().as_str(), "" | "none" | "open" | "explore")
            }) {
                return Err(fail(
                    "Уже настроен другой файловый менеджер. Сохранены прежние настройки.",
                ));
            }
            Ok(x)
        })
        .collect()
}
fn pack(old: &[Before]) -> String {
    let mut out = String::from("Pixel Files HKCU v1\n");
    for (class, b) in TYPES.iter().zip(old) {
        out += &format!(
            "{class}|{}|{}|{}\n",
            b.class as u8,
            b.shell as u8,
            b.value.as_deref().unwrap_or("<absent>")
        );
    }
    out
}
fn unpack(data: &str) -> R<Vec<Before>> {
    let mut lines = data.lines();
    let bad = || fail("Повреждена резервная копия настроек");
    if lines.next() != Some("Pixel Files HKCU v1") {
        return Err(bad());
    }
    let mut out = Vec::new();
    for class in TYPES {
        let v: Vec<_> = lines.next().ok_or_else(bad)?.split('|').collect();
        if v.len() != 4
            || v[0] != class
            || !matches!(v[1], "0" | "1")
            || !matches!(v[2], "0" | "1")
            || !matches!(
                v[3].to_lowercase().as_str(),
                "<absent>" | "" | "none" | "open" | "explore"
            )
        {
            return Err(bad());
        }
        out.push(Before {
            class: v[1] == "1",
            shell: v[2] == "1",
            value: (v[3] != "<absent>").then(|| v[3].into()),
        });
    }
    if lines.next().is_some() {
        return Err(bad());
    }
    Ok(out)
}
fn apply(s: &mut impl Store, old: &[Before], cmd: &str) -> R<()> {
    if snapshot(s)? != old {
        return Err(fail("Настройки уже изменились. Повторите проверку."));
    }
    for class in TYPES {
        let [_, _, c, d] = paths(class);
        s.put(&d, Some(cmd))?;
        s.put(&c, Some(TITLE))?;
    }
    for (class, before) in TYPES.iter().zip(old) {
        let [_, b, _, d] = paths(class);
        if s.get(&b)?.flatten() != before.value || s.get(&d)?.flatten().as_deref() != Some(cmd) {
            return Err(fail("Конфликт при настройке папок"));
        }
        s.put(&b, Some(VERB))?;
    }
    if !matches_current(s, cmd) {
        return Err(fail("Не удалось проверить изменение"));
    }
    Ok(())
}
fn matches_current(s: &impl Store, cmd: &str) -> bool {
    TYPES.iter().all(|name| {
        let [_, b, _, d] = paths(name);
        s.get(&b).ok().flatten().flatten().as_deref() == Some(VERB)
            && s.get(&d).ok().flatten().flatten().as_deref() == Some(cmd)
    })
}
fn undo(s: &mut impl Store, old: &[Before], cmd: &str) -> R<()> {
    let mut conflict = false;
    for (class, before) in TYPES.iter().zip(old).rev() {
        let [a, b, c, d] = paths(class);
        let registered = s.get(&d)?.flatten();
        let label = s.get(&c)?.flatten();
        if registered.as_deref().is_some_and(|v| v != cmd)
            || label.as_deref().is_some_and(|v| v != TITLE)
        {
            conflict = true;
            continue;
        }
        if s.get(&b)?.flatten().as_deref() == Some(VERB) {
            s.put(&b, before.value.as_deref())?;
            if s.get(&b)?.flatten() != before.value {
                return Err(fail("Невозможно подтвердить восстановление"));
            }
        }
        if registered.is_some() {
            s.put(&d, None)?;
        }
        s.trim(&d)?;
        if label.is_some() {
            s.put(&c, None)?;
        }
        s.trim(&c)?;
        if !before.shell {
            s.trim(&b)?;
        }
        if !before.class {
            s.trim(&a)?;
        }
    }
    if conflict {
        Err(fail("Команда изменена извне. Чужие данные не затронуты."))
    } else {
        Ok(())
    }
}
pub fn folder() -> R<PathBuf> {
    let base = PathBuf::from(env::var_os("LOCALAPPDATA").ok_or_else(|| fail("Нет LocalAppData"))?);
    if !base.is_absolute() {
        return Err(fail("Некорректный путь LocalAppData"));
    }
    Ok(base.join("Pixel Files").join("Shell"))
}
fn command(dir: &Path) -> String {
    format!(
        r#""{}" --folder "%1\.""#,
        dir.join("Pixel Files.exe").display()
    )
}
fn unique(path: &Path, bytes: &[u8]) -> R<()> {
    let mut f = File::create_new(path)?;
    f.write_all(bytes)?;
    f.sync_all()
}
fn copy_handler(dir: &Path) -> R<()> {
    let dest = dir.join("Pixel Files.exe");
    let data = fs::read(env::current_exe()?)?;
    if dest.try_exists()? {
        let metadata = dest.symlink_metadata()?;
        if !metadata.is_file()
            || metadata.file_attributes() & 0x400 != 0
            || metadata.len() != data.len() as u64
            || fs::read(&dest)? != data
        {
            return Err(fail(
                "В папке Shell уже есть другая версия. Сначала верните Проводник.",
            ));
        }
    } else {
        unique(&dest, &data)?;
    }
    if fs::read(dest)? != data {
        return Err(fail("Не удалось проверить обработчик папок"));
    }
    Ok(())
}
pub fn active() -> bool {
    folder().is_ok_and(|d| matches_current(&User, &command(&d)))
}
pub fn pending() -> bool {
    folder().is_ok_and(|d| d.join("active.txt").is_file())
}
pub fn change(enable: bool) -> R<()> {
    let dir = folder()?;
    fs::create_dir_all(&dir)?;
    let _lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(dir.join("action.lock"))?;
    let file = dir.join("active.txt");
    let cmd = command(&dir);
    let mut u = User;
    let result = if enable {
        if file.exists() {
            return if active() {
                Ok(())
            } else {
                Err(fail("Выполните восстановление перед включением"))
            };
        }
        let old = snapshot(&u)?;
        let bytes = pack(&old);
        copy_handler(&dir)?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        unique(&dir.join(format!("before-{stamp}.txt")), bytes.as_bytes())?;
        unique(&file, bytes.as_bytes())?;
        if unpack(&fs::read_to_string(&file)?)? != old {
            return Err(fail("Не удалось проверить резервную копию"));
        }
        let r = apply(&mut u, &old, &cmd);
        if r.is_err() && undo(&mut u, &old, &cmd).is_ok() {
            fs::remove_file(&file)?;
        }
        r
    } else {
        if !file.try_exists()? {
            return if active() {
                Err(fail("Не найдена резервная копия"))
            } else {
                Ok(())
            };
        }
        let old = unpack(&fs::read_to_string(&file)?)?;
        undo(&mut u, &old, &cmd)?;
        fs::remove_file(&file)
    };
    unsafe {
        SHChangeNotify(0x8000000, 0x2000, 0, 0);
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    #[derive(Default)]
    struct Fake(HashMap<String, Option<String>>);
    impl Store for Fake {
        fn get(&self, p: &str) -> R<Option<Option<String>>> {
            Ok(self.0.get(p).cloned())
        }
        fn put(&mut self, p: &str, v: Option<&str>) -> R<()> {
            self.0.insert(p.into(), v.map(Into::into));
            Ok(())
        }
        fn trim(&mut self, p: &str) -> R<()> {
            if self.0.get(p) == Some(&None) {
                self.0.remove(p);
            }
            Ok(())
        }
    }
    #[test]
    fn round_trip() {
        let mut db = Fake::default();
        let [a, b, _, _] = paths("Drive");
        db.put(&a, None).unwrap();
        db.put(&b, Some("none")).unwrap();
        let orig = db.0.clone();
        let old = snapshot(&db).unwrap();
        assert_eq!(unpack(&pack(&old)).unwrap(), old);
        apply(&mut db, &old, "file").unwrap();
        assert!(matches_current(&db, "file"));
        undo(&mut db, &old, "file").unwrap();
        assert_eq!(db.0, orig);
    }
    #[test]
    fn never_clobber() {
        let mut db = Fake::default();
        let [_, b, _, _] = paths("Directory");
        let old = snapshot(&db).unwrap();
        apply(&mut db, &old, "file").unwrap();
        db.put(&b, Some("ExternalApp")).unwrap();
        undo(&mut db, &old, "file").unwrap();
        assert_eq!(db.get(&b).unwrap().flatten().unwrap(), "ExternalApp");
        assert!(snapshot(&db).is_err());
    }
    #[test]
    fn partial_install() {
        let mut db = Fake::default();
        let old = snapshot(&db).unwrap();
        db.put(&paths("Directory")[3], Some("file")).unwrap();
        undo(&mut db, &old, "file").unwrap();
        assert!(db.0.is_empty());
        assert!(unpack("damaged").is_err());
    }
}
