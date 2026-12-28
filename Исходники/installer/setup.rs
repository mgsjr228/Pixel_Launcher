#![windows_subsystem = "windows"]
#![allow(dead_code)]
#[path = "../native/config.rs"]
mod config;
#[path = "../native/layout.rs"]
mod layout;
#[path = "../native/login.rs"]
mod login;
#[path = "../native/paint.rs"]
mod paint;
#[path = "../native/platform.rs"]
mod platform;
use paint::*;
use platform::*;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
use windows::Win32::{System::Com::CoTaskMemFree, UI::Shell::*};
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
const PAYLOAD: &[u8] = include_bytes!("../bin/Pixel Launcher.exe");
fn desktop() -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None).ok()?;
        let folder = p.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(p.0.cast()));
        folder
    }
}
fn identical(p: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    p.symlink_metadata().is_ok_and(|i| {
        i.is_file() && i.file_attributes() & 0x400 == 0 && i.len() == PAYLOAD.len() as u64
    }) && fs::read(p).is_ok_and(|b| b == PAYLOAD)
}
fn dest(folder: &Path) -> io::Result<PathBuf> {
    // Prefer an existing verified copy, even if a formerly occupied name
    // became free. Otherwise the old, versioned copy cannot be uninstalled.
    let mut free = None;
    for n in 0..100 {
        let name = match n {
            0 => "Pixel Launcher".into(),
            1 => format!("Pixel Launcher {}", env!("CARGO_PKG_VERSION")),
            _ => format!("Pixel Launcher {} ({n})", env!("CARGO_PKG_VERSION")),
        };
        let path = folder.join(format!("{name}.exe"));
        if path.try_exists()? {
            if identical(&path) {
                return Ok(path);
            }
        } else if free.is_none() {
            free = Some(path);
        }
    }
    free.ok_or_else(|| io::ErrorKind::AlreadyExists.into())
}
fn install(folder: &Path) -> io::Result<PathBuf> {
    let path = dest(folder)?;
    if identical(&path) {
        return Ok(path);
    }
    let tmp = folder.join(format!(".Pixel-{}-{}.tmp", std::process::id(), time()));
    let mut f = fs::File::create_new(&tmp)?;
    let result = (|| {
        f.write_all(PAYLOAD)?;
        f.sync_all()?;
        drop(f);
        if !identical(&tmp) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        // MoveFileW never replaces a file that appeared after the name check.
        use windows::{core::PCWSTR, Win32::Storage::FileSystem::MoveFileW};
        unsafe {
            MoveFileW(
                PCWSTR(wide(&tmp.to_string_lossy()).as_ptr()),
                PCWSTR(wide(&path.to_string_lossy()).as_ptr()),
            )
        }
        .map_err(io::Error::other)?;
        Ok(path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

// Remove only this setup's verified payload. Keep preferences for reinstall.
fn uninstall(path: &Path, startup: &login::Startup, live: bool) -> io::Result<()> {
    if !identical(path) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    if live {
        use windows::Win32::{
            Foundation::{HWND, LPARAM, WPARAM},
            UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE},
        };
        let mut h = 0;
        loop {
            h = unsafe {
                FindWindowExW(
                    0,
                    h,
                    wide("PixelDesktop.Native5").as_ptr(),
                    wide("Pixel Launcher · Док").as_ptr(),
                )
            };
            if h == 0 {
                break;
            }
            let process = pid(h);
            if !info(process)
                .0
                .eq_ignore_ascii_case(&path.to_string_lossy())
            {
                continue;
            }
            unsafe {
                let handle = OpenProcess(0x100000, 0, process);
                if handle == 0 {
                    return Err(io::Error::last_os_error());
                }
                let stopped = PostMessageW(HWND(h as _), WM_CLOSE, WPARAM(0), LPARAM(0)).is_ok()
                    && WaitForSingleObject(handle, 10000) == 0;
                CloseHandle(handle);
                if !stopped {
                    return Err(io::ErrorKind::WouldBlock.into());
                }
            }
            if let Some(local) = std::env::var_os("LOCALAPPDATA") {
                let journal = PathBuf::from(local)
                    .join("Pixel Desktop")
                    .join("Pixel.guard4");
                if fs::read_to_string(journal).is_ok_and(|v| {
                    v.split_whitespace()
                        .nth(2)
                        .and_then(|x| x.parse::<u32>().ok())
                        == Some(process)
                }) {
                    return Err(io::Error::other("Сначала верните панель Windows"));
                }
            }
            break;
        }
    }
    if !identical(path) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    startup.set(false)?;
    for _ in 0..35 {
        if fs::remove_file(path).is_ok() {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(80));
        if !identical(path) {
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
    Err(io::Error::other(
        "Закройте окна Pixel Files и попробуйте ещё раз",
    ))
}
fn check_dock_slot() -> io::Result<()> {
    let name = wide(DOCK_MUTEX);
    let mutex = unsafe { CreateMutexW(0, 0, name.as_ptr()) };
    if mutex == 0 {
        return Err(io::Error::last_os_error());
    }
    let busy = unsafe { GetLastError() == 183 };
    unsafe {
        CloseHandle(mutex);
    }
    if busy {
        return Err(io::Error::other(OTHER_DOCK));
    }
    Ok(())
}
fn start_payload(path: &Path, folder: &Path) -> io::Result<std::process::Child> {
    if !identical(path) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    std::process::Command::new(path)
        .arg("--installed")
        .current_dir(folder)
        .spawn()
}
fn draw(k: f32, path: &Path, done: bool, removing: bool, hot: i32) -> Canvas {
    let mut c = Canvas::new(492, 368, k);
    c.card(0, 0, 492, 368, 30, 0xff202b3c);
    let petals = (0..240)
        .map(|n| {
            let a = n as f32 * std::f32::consts::TAU / 240.;
            let r = 29. + 2.6 * (10. * a).cos();
            [60. + r * a.cos(), 57. + r * a.sin()]
        })
        .collect::<Vec<_>>();
    c.poly(&petals, 0xffd8bcfc);
    for i in -1..=1 {
        for j in -1..=1 {
            c.circle(60. + i as f32 * 9., 57. + j as f32 * 9., 2.5, 0xff173b5b);
        }
    }
    c.text("Pixel Launcher", 108, 22, 300, 38, 25, 0xfff0f5ff, 1, 0);
    c.text(
        concat!("Версия ", env!("CARGO_PKG_VERSION"), "    ·    Windows x64"),
        109,
        56,
        300,
        25,
        13,
        0xffacc2d7,
        0,
        0,
    );
    c.text(
        if hot == -3 {
            "Запускаем док…"
        } else if removing {
            "Удалить Pixel Launcher?"
        } else if done {
            "Pixel Launcher уже установлен"
        } else {
            "Установка на рабочий стол"
        },
        30,
        101,
        430,
        36,
        22,
        0xffeef5ff,
        1,
        0,
    );
    let lines = if hot == -3 {
        [
            "Ждём появления дока Pixel Launcher.",
            "Настройки прежней версии сохранятся.",
        ]
    } else if removing {
        [
            "Док закроется, панель Windows вернётся. Ярлык",
            "автозапуска и EXE будут удалены. Настройки останутся.",
        ]
    } else if done {
        [
            "Запустите док с рабочего стола. Автозапуск и панель",
            "задач можно настроить в разделе «Док».",
        ]
    } else {
        [
            "При первой установке док запускается при входе, панель",
            "Windows скрыта до выхода. Обе опции в разделе «Док».",
        ]
    };
    for (i, s) in lines.iter().enumerate() {
        c.text(s, 31, 143 + i as i32 * 21, 430, 24, 14, 0xffbbcde1, 0, 0);
    }
    c.card(30, 204, 432, 72, 19, 0xff30374c);
    c.glyph(0xe7f4, 64, 239, 25, 0xffd8bcfc);
    c.text(
        &path.file_name().unwrap().to_string_lossy(),
        96,
        213,
        340,
        26,
        15,
        0xffe3f1ff,
        1,
        0,
    );
    c.text(
        &path.parent().unwrap().to_string_lossy(),
        96,
        237,
        345,
        22,
        13,
        0xffbdcee2,
        0,
        0,
    );
    for (i, (x, y, w, s)) in [
        (424, 23, 44, "×"),
        (
            183,
            297,
            115,
            if done && !removing {
                "Удалить"
            } else {
                "Отмена"
            },
        ),
        (
            310,
            297,
            152,
            if removing {
                "Удалить"
            } else if done {
                "Запустить"
            } else {
                "Установить"
            },
        ),
    ]
    .iter()
    .copied()
    .enumerate()
    {
        if hot == -3 && i != 0 {
            continue;
        }
        let active = hot == i as i32;
        let main = i == 2;
        c.card(
            x,
            y,
            w,
            44,
            22,
            match (main, active) {
                (true, true) => 0xffc9e6ff,
                (true, false) => 0xffd8bcfc,
                (false, true) => 0xff354659,
                _ => 0xff273545,
            },
        );
        c.text(
            s,
            x,
            y,
            w,
            44,
            if i == 0 { 23 } else { 15 },
            if main { 0xff092c46 } else { 0xffcde5ff },
            1,
            1,
        );
    }
    c.flush();
    c
}
fn test() -> io::Result<()> {
    let temp = std::env::temp_dir().join(format!(
        "Pixel Launcher тест {} {}",
        std::process::id(),
        time()
    ));
    fs::create_dir(&temp)?;
    let p = install(&temp)?;
    assert!(identical(&p) && install(&temp)? == p);
    let result = std::process::Command::new(&p)
        .arg("--self-test")
        .arg(env!("CARGO_PKG_VERSION"))
        .status()?;
    assert!(result.success());
    fs::write(&p, b"existing")?;
    let b = install(&temp)?;
    assert_ne!(b, p);
    assert!(identical(&b) && fs::read(&p)? == b"existing");
    fs::remove_file(&p)?;
    assert_eq!(dest(&temp)?, b);
    assert_eq!(install(&temp)?, b);
    assert!(!p.exists());
    fs::write(&p, b"existing")?;
    let scratch = temp.join("Startup");
    fs::create_dir(&scratch)?;
    let entry = login::Startup::in_dir(scratch.clone(), b.clone());
    let link = scratch.join("Pixel Launcher.lnk");
    fs::write(&link, b"other")?;
    assert!(entry.set(true).is_err());
    entry.set(false)?;
    assert_eq!(fs::read(&link)?, b"other");
    fs::remove_file(&link)?;
    entry.set(true)?;
    assert!(entry.enabled());
    entry.set(true)?;
    assert_eq!(fs::read_dir(&scratch)?.count(), 1);
    entry.set(false)?;
    assert!(!link.exists());
    entry.set(true)?;
    assert!(uninstall(&p, &entry, false).is_err());
    uninstall(&b, &entry, false)?;
    assert!(!b.exists() && !link.exists() && p.is_file());
    fs::remove_dir(scratch)?;
    fs::remove_file(&p)?;
    fs::remove_dir(temp)
}
fn run() -> io::Result<()> {
    let folder = desktop().ok_or(io::ErrorKind::NotFound)?;
    let mut path = dest(&folder)?;
    let done = identical(&path);
    let mut removing = false;
    let a = monitors()[0].1.work;
    let k = dpi()
        .min((a.w() - 12) as f32 / 492.)
        .min((a.h() - 12) as f32 / 368.);
    let mut x = a.l + (a.w() - (492. * k) as i32) / 2;
    let mut y = a.t + (a.h() - (368. * k) as i32) / 2;
    register();
    let h = create("Установка", false, false, true, false);
    let mut hot = -2;
    let mut down = -1;
    let mut launching: Option<(std::process::Child, i64)> = None;
    let mut drag = None;
    timer(h, 32);
    let c = draw(k, &path, done, removing, -1);
    present(h, &c, x, y, 0, 255, false);
    activate(h);
    loop {
        let Some(e) = wait() else {
            break;
        };
        let p = cursor();
        if let Some((dx, dy)) = drag {
            x = p.x - dx;
            y = p.y - dy;
            hot = -2;
        }
        let u = ((p.x - x) as f32 / k) as i32;
        let v = ((p.y - y) as f32 / k) as i32;
        if let Some((child, deadline)) = launching.as_mut() {
            if let Some(result) = child.try_wait()? {
                return Err(io::Error::other(if result.code() == Some(BUSY_EXIT) {
                    OTHER_DOCK
                } else {
                    "Процесс завершился до появления дока. Повторите запуск с рабочего стола."
                }));
            }
            if dock_window(Some(child.id())).is_some_and(visible) {
                break;
            }
            if time() >= *deadline {
                return Err(io::Error::other("Файлы установлены, но появление дока не подтверждено. Проверьте запуск с рабочего стола."));
            }
            if e.is_some_and(|evt| {
                evt.msg == 0x10
                    || evt.msg == 0x100 && evt.wp == 27
                    || evt.msg == 0x202 && (424..468).contains(&u) && (23..67).contains(&v)
            }) {
                break;
            }
            continue;
        }
        let on = if (424..468).contains(&u) && (23..67).contains(&v) {
            0
        } else if (297..341).contains(&v) && (183..298).contains(&u) {
            1
        } else if (297..341).contains(&v) && (310..462).contains(&u) {
            2
        } else {
            -1
        };
        if on != hot {
            hot = on;
            let c = draw(k, &path, done, removing, hot);
            present(h, &c, x, y, 0, 255, false);
        }
        if let Some(e) = e {
            if e.msg == 0x10 || e.msg == 0x100 && e.wp == 27 {
                break;
            }
            if e.msg == 0x201 {
                down = on;
                if v < 95 && on < 0 {
                    drag = Some((p.x - x, p.y - y));
                    unsafe {
                        SetCapture(h);
                    }
                }
            }
            if e.msg == 0x202 || e.msg == 0x100 && e.wp == 13 {
                drag = None;
                unsafe {
                    ReleaseCapture();
                }
                if e.msg == 0x202 && (on != down || on < 0) {
                    continue;
                }
                if e.msg == 0x202 && on == 0 {
                    break;
                }
                if e.msg == 0x202 && on == 1 {
                    if !done {
                        break;
                    }
                    removing = !removing;
                    hot = -2;
                    continue;
                }
                if removing {
                    if e.msg != 0x202 {
                        continue;
                    }
                    uninstall(&path, &login::Startup::for_exe(path.clone())?, true)?;
                    message("Pixel Launcher удалён. Ваши настройки сохранены.");
                    break;
                }
                check_dock_slot()?;
                if !done {
                    if folder.join("Pixel.portable").exists() {
                        return Err(io::Error::other(
                            "На рабочем столе есть маркер переносной сборки",
                        ));
                    }
                    path = install(&folder)?;
                }
                let child = start_payload(&path, &folder)?;
                launching = Some((child, time() + 20000));
                let c = draw(k, &path, done, false, -3);
                present(h, &c, x, y, 0, 255, false);
            }
        }
    }
    Ok(())
}
fn main() {
    unsafe {
        RoInitialize(0);
    }
    if std::env::args().nth(1).as_deref() == Some("--test-install") {
        if let Err(e) = test() {
            eprintln!("installer test error {e:?}");
            std::process::exit(1);
        }
        return;
    }
    if !paint::init() {
        return;
    }
    if let Err(e) = run() {
        message(&format!("Не удалось завершить установку. {e}"));
    }
}
