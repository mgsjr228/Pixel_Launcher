#![windows_subsystem = "windows"]
#![allow(dead_code)]
#[path = "../native/config.rs"]
mod config;
#[path = "../native/layout.rs"]
mod layout;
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
const PAYLOAD: &[u8] = include_bytes!("../bin/Pixel Desktop.exe");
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
    for n in 0..100 {
        let name = match n {
            0 => "Pixel Desktop".into(),
            1 => format!("Pixel Desktop {}", env!("CARGO_PKG_VERSION")),
            _ => format!("Pixel Desktop {} ({n})", env!("CARGO_PKG_VERSION")),
        };
        let path = folder.join(format!("{name}.exe"));
        if !path.try_exists()? || identical(&path) {
            return Ok(path);
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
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
fn draw(k: f32, path: &Path, done: bool, hot: i32) -> Canvas {
    let mut c = Canvas::new(492, 368, k);
    c.card(0, 0, 492, 368, 30, 0xff192431);
    let petals = (0..240)
        .map(|n| {
            let a = n as f32 * std::f32::consts::TAU / 240.;
            let r = 29. + 2.6 * (10. * a).cos();
            [60. + r * a.cos(), 57. + r * a.sin()]
        })
        .collect::<Vec<_>>();
    c.poly(&petals, 0xffbbdfff);
    for i in -1..=1 {
        for j in -1..=1 {
            c.circle(60. + i as f32 * 9., 57. + j as f32 * 9., 2.5, 0xff173b5b);
        }
    }
    c.text("Pixel Desktop", 108, 22, 300, 38, 25, 0xfff0f5ff, 1, 0);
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
        if done {
            "Всё готово"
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
    let lines = if done {
        [
            "Запускайте Pixel Desktop с рабочего стола. Скрытие панели",
            "задач Windows можно включить в настройках дока.",
        ]
    } else {
        [
            "Лаунчер установится только для вас. Права администратора",
            "и подключение к интернету не нужны.",
        ]
    };
    for (i, s) in lines.iter().enumerate() {
        c.text(s, 31, 143 + i as i32 * 21, 430, 24, 14, 0xffbbcde1, 0, 0);
    }
    c.card(30, 204, 432, 72, 19, 0xff253445);
    c.glyph(0xe7f4, 64, 239, 25, 0xffa6d4ff);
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
        (183, 297, 115, if done { "Готово" } else { "Отмена" }),
        (
            310,
            297,
            152,
            if done {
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
                (true, false) => 0xffa6d4ff,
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
        "Pixel Desktop тест {} {}",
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
    fs::remove_file(&b)?;
    fs::remove_file(&p)?;
    fs::remove_dir(temp)
}
fn run() -> io::Result<()> {
    let folder = desktop().ok_or(io::ErrorKind::NotFound)?;
    let mut path = dest(&folder)?;
    let mut done = identical(&path);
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
    let mut drag = None;
    timer(h, 32);
    let c = draw(k, &path, done, -1);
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
            let c = draw(k, &path, done, hot);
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
                if e.msg == 0x202 && on < 2 {
                    break;
                }
                if done {
                    if identical(&path) {
                        std::process::Command::new(&path)
                            .current_dir(&folder)
                            .spawn()?;
                        break;
                    } else {
                        return Err(io::ErrorKind::InvalidData.into());
                    }
                }
                path = install(&folder)?;
                done = true;
                hot = -2;
            }
        }
    }
    Ok(())
}
fn main() {
    if std::env::args().nth(1).as_deref() == Some("--test-install") {
        std::process::exit(if test().is_ok() { 0 } else { 1 });
    }
    unsafe {
        RoInitialize(0);
    }
    if !paint::init() {
        return;
    }
    if let Err(e) = run() {
        message(&format!("Не удалось завершить установку. {e}"));
    }
}
