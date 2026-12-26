use crate::{app::App, platform::*, shell::Guard, view::*};
use std::{io::Write, path::Path, thread::sleep, time::Duration};
thread_local! {pub static FILE_CHILD:std::cell::RefCell<Option<std::process::Child>>=const{std::cell::RefCell::new(None)};}
fn pump(ms: i64) {
    use windows::Win32::UI::WindowsAndMessaging::*;
    let end = time() + ms;
    unsafe {
        let mut m = MSG::default();
        while time() < end {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            sleep(Duration::from_millis(7));
        }
    }
}
pub fn exercise(dir: &Path, arg: &str) -> Result<i32, String> {
    std::panic::set_hook(Box::new(|info| {
        let _ = std::fs::write(crate::update::profile().join("panic.txt"), info.to_string());
    }));
    if arg.starts_with("--fixture-") {
        let h = std::env::args().nth(2).unwrap().parse().unwrap();
        let mut g = Guard::default();
        if !g.acquire(h, 0, 0) {
            return Ok(43);
        }
        assert!(!visible(h));
        sleep(Duration::from_millis(250));
        if arg == "--fixture-crash" {
            std::process::exit(47);
        }
        if arg == "--fixture-stall" {
            sleep(Duration::from_millis(12000));
        }
        g.release();
        return Ok(0);
    }
    let mut report = std::fs::File::create(dir.join("checks.txt")).unwrap();
    let mut a = App::new(0, true);
    a.start(false);
    assert!(visible(a.hwnd[DOCK]));
    writeln!(report, "PASS native dock HWND and layered bitmap").unwrap();
    a.dismiss();
    for i in [START, SHADE, HUB] {
        a.open(i, false);
        a.render(time());
        let t = a.anim[i].start;
        let (pos, opacity) = a.anim[i].sample(t + 65);
        if a.moving() {
            assert!(pos > 0. && pos < 1. && opacity > 0. && opacity < 1.);
        }
        sleep(Duration::from_millis(65));
        let t = time();
        let old = a.anim[i].sample(t);
        a.set(i, false);
        assert!((old.0 - a.anim[i].sample(t).0).abs() < 0.05);
        a.set(i, true);
        a.render(time() + 500);
        assert!(visible(a.hwnd[i]));
        for j in 0..8 {
            a.set(i, j % 2 == 1);
            a.render(time());
        }
        a.event(Event {
            h: a.hwnd[i],
            msg: 0x100,
            wp: 27,
            lp: 0,
        });
        a.render(time() + 500);
        assert!(!visible(a.hwnd[i]));
        writeln!(report, "PASS {} reversal, repeat and Escape", TITLES[i]).unwrap();
    }
    a.motion = false;
    a.open(START, false);
    a.render(time());
    assert!(visible(a.hwnd[START]));
    a.dismiss();
    a.render(time());
    assert!(!visible(a.hwnd[START]));
    writeln!(report, "PASS reduced motion").unwrap();
    // Drive the normal mouse handlers with coordinates from the actual drawn frames.
    fn click(a: &mut App, i: usize, what: Act) {
        let f = a.frame[i].as_ref().unwrap();
        let hit = f.hits.iter().find(|h| h.a == what).unwrap();
        let p = Pt {
            x: f.x + sc((hit.r.l + hit.r.r) / 2, f.k),
            y: f.y + sc((hit.r.t + hit.r.b) / 2, f.k),
        };
        a.press(i, p);
        a.release(p);
        a.render(time() + 500);
    }
    for _ in 0..3 {
        click(&mut a, DOCK, Act::Start);
        assert!(visible(a.hwnd[START]));
        click(&mut a, DOCK, Act::Start);
        assert!(!visible(a.hwnd[START]));
    }
    a.open(SHADE, false);
    a.render(time());
    click(&mut a, SHADE, Act::Edit);
    assert!(a.ui.editing);
    click(&mut a, SHADE, Act::Save);
    assert!(!a.ui.editing);
    a.dismiss();
    a.render(time());
    let original = a.ui.cfg.clone();
    click(&mut a, DOCK, Act::Hub(4));
    assert!(a.show[HUB]);
    click(&mut a, DOCK, Act::Hub(4));
    assert!(!a.show[HUB]);
    writeln!(report, "PASS dock Island open/close by chip").unwrap();
    a.open(HUB, false);
    a.render(time() + 500);
    use crate::island::Action as I;
    click(&mut a, HUB, Act::IslandAction(I::Tab(2)));
    click(&mut a, HUB, Act::IslandAction(I::New));
    for c in "Новая задача".chars() {
        a.event(Event {
            h: a.hwnd[HUB],
            msg: 0x102,
            wp: c as usize,
            lp: 0,
        });
    }
    for cmd in [I::Commit, I::Status(0), I::Edit(0)] {
        click(&mut a, HUB, Act::IslandAction(cmd));
    }
    assert_eq!(a.ui.hub.draft, "Новая задача");
    for cmd in [
        I::Delete(0),
        I::Delete(0),
        I::Tab(3),
        I::Month(1),
        I::Tab(0),
        I::Timer,
        I::Timer,
        I::Reset,
        I::Tab(1),
    ] {
        click(&mut a, HUB, Act::IslandAction(cmd));
    }
    assert!(a.frame[HUB]
        .as_ref()
        .unwrap()
        .hits
        .iter()
        .any(|v| matches!(v.a, Act::OpenPath(_))));
    a.dismiss();
    a.render(time() + 500);
    assert!(a.ui.cfg.pins.iter().any(|id| id == crate::suite::FILES));
    writeln!(
        report,
        "PASS Island tabs, local tasks, dates, timer, known folders, Pixel Files pin"
    )
    .unwrap();
    a.open(OPTIONS, false);
    a.render(time());
    for section in 1..10 {
        click(&mut a, OPTIONS, Act::Section(section));
        assert_eq!(a.ui.section, section);
    }
    a.set(OPTIONS, false);
    a.render(time());
    assert_eq!(a.ui.cfg, original);
    writeln!(
        report,
        "PASS click handlers, Start toggle, tile editor, settings, profile"
    )
    .unwrap();
    let file_id = crate::suite::FILES;
    a.ui.apps.scan();
    if a.ui.apps.entries[file_id].windows.is_empty() {
        click(&mut a, DOCK, Act::Dock(file_id.into()));
    } else {
        a.launch_files(1, None);
    }
    let mut child = FILE_CHILD
        .with_borrow_mut(|c| c.take())
        .expect("File window");
    let due = time() + 5000;
    let win = loop {
        pump(40);
        a.ui.apps.scan();
        if let Some(w) = a.ui.apps.entries[file_id]
            .windows
            .iter()
            .find(|v| v.pid == child.id())
        {
            break w.clone();
        }
        assert!(time() < due, "No file window for child");
    };
    assert!(win.title.ends_with(" — Pixel Files"));
    pump(210);
    let event = pull_dir_event().expect("pin to dock message");
    a.event(event);
    let dir_pin = format!("dir|{}", dir.display());
    assert!(a.ui.cfg.pins.contains(&dir_pin));
    a.ui.cfg.pins.retain(|s| s != &dir_pin);
    for progress in [256 + 42, 0] {
        a.event(Event {
            h: a.hwnd[DOCK],
            msg: 0x8054,
            wp: win.h as usize,
            lp: progress,
        });
        assert_eq!(
            a.ui.hub.transfer.map(|v| v.pct),
            if progress == 0 { None } else { Some(42) }
        );
    }
    a.launch_files(1, None);
    let mut second = FILE_CHILD.with_borrow_mut(|c| c.take()).unwrap();
    let due = time() + 6000;
    let other = loop {
        pump(40);
        a.ui.apps.scan();
        if let Some(w) = a.ui.apps.entries[file_id]
            .windows
            .iter()
            .find(|w| w.pid == second.id())
        {
            break w.clone();
        }
        assert!(time() < due, "second file window");
    };
    pump(150);
    assert!(a.ui.apps.entries[file_id].windows.len() >= 2);
    a.dirty[DOCK] = true;
    a.render(time() + 500);
    click(&mut a, DOCK, Act::Dock(file_id.into()));
    assert!(a.show[CHOICE]);
    a.dismiss();
    assert!(other.call(5, 0));
    assert!(second.wait().unwrap().success());
    writeln!(
        report,
        "PASS two independent Pixel Files windows share a dock group and expose the window chooser"
    )
    .unwrap();
    assert!(win.call(5, 0));
    assert!(child.wait().unwrap().success());
    a.ui.apps.scan();
    assert!(!a.ui.apps.entries[file_id]
        .windows
        .iter()
        .any(|w| w.h == win.h));
    writeln!(report,"PASS dock to Pixel Files process, live window grouping, folder pin via WM_COPYDATA, progress message, close").unwrap();
    // Isolated resizable, transparent test window. Never touch someone else's window.
    unsafe {
        use windows::{
            core::w,
            Win32::{
                Foundation::HWND,
                UI::WindowsAndMessaging::{DestroyWindow, SetLayeredWindowAttributes, LWA_ALPHA},
            },
        };
        let h = CreateWindowExW(
            0x080800a0,
            w!("STATIC").as_ptr(),
            w!("Pixel QA").as_ptr(),
            0x80040000,
            130,
            132,
            410,
            300,
            0,
            0,
            GetModuleHandleW(0),
            0,
        );
        assert_ne!(h, 0);
        SetLayeredWindowAttributes(
            HWND(h as _),
            windows::Win32::Foundation::COLORREF(0),
            0,
            LWA_ALPHA,
        )
        .unwrap();
        ShowWindow(h, 8);
        let init = bounds(h);
        let pid = std::process::id();
        let mut entry = crate::catalog::Entry::placeholder("qa");
        entry.windows.push(crate::catalog::Win {
            h,
            pid,
            title: "Pixel QA".into(),
        });
        a.ui.apps.entries.insert("qa".into(), entry);
        a.ui.apps.running.insert(0, "qa".into());
        a.ui.hub.target = Some((h, pid));
        a.ui.hub.tab = 4;
        a.open(HUB, false);
        a.render(time() + 500);
        click(&mut a, HUB, Act::Place(h, pid, 0));
        pump(75);
        let l = bounds(h);
        assert!(l.w() > init.w());
        a.place_window(h, pid, 1);
        pump(80);
        let right = bounds(h);
        assert!(right.l > l.l);
        a.place_window(h, pid, 3);
        pump(80);
        assert!(bounds(h).h() < right.h());
        a.place_window(h, pid, 9);
        pump(90);
        let orig = bounds(h);
        assert!((init.w() - orig.w()).abs() <= 2 && (init.h() - orig.h()).abs() <= 2);
        DestroyWindow(HWND(h as _)).unwrap();
        a.ui.apps.running.remove(0);
        a.ui.apps.entries.remove("qa");
        a.ui.hub.target = None;
        writeln!(
            report,
            "PASS live native window left/right/quarter/restore via Rust manager"
        )
        .unwrap();
    }
    let mut n = 0;
    for (w, h) in [(1280, 720), (1920, 1080), (3440, 1440)] {
        for dpi in [1., 1.25, 1.5] {
            a.ui.screen.work = Rect {
                l: 0,
                t: 0,
                r: w,
                b: h,
            };
            a.ui.screen.bounds = a.ui.screen.work;
            a.ui.dpi = dpi;
            for (width, height) in [
                (390, 555),
                (316, 680),
                (350, 764),
                (520, 360),
                (292, 1020),
                (400, 548),
            ] {
                a.ui.cfg.set("Width", width);
                a.ui.cfg.set("Height", height);
                let f = a.ui.shade();
                assert!(f.x >= 0 && f.x + f.c.w <= w + 1 && f.y + f.c.h <= h + 1);
                for tab in 0..5 {
                    a.ui.hub.tab = tab;
                    let f = a.ui.hub_frame();
                    assert!(f.x >= 0 && f.x + f.c.w <= w + 1 && f.y + f.c.h <= h + 1);
                }
                let f = a.ui.start();
                assert!(f.y >= -2);
                n += 1;
            }
        }
    }
    writeln!(report, "PASS {n} layouts and DPI").unwrap();
    a.ui.dpi = 1.;
    a.ui.screen.work = Rect {
        l: 0,
        t: 0,
        r: 1920,
        b: 1080,
    };
    for section in 0..10 {
        a.ui.section = section;
        let f = a.ui.options();
        assert!(f.hits.len() > 11);
    }
    a.ui.editing = true;
    let f = a.ui.shade();
    assert!(f.hits.iter().any(|h| matches!(h.a, Act::Drag(..))));
    writeln!(report, "PASS 10 settings tabs and tile editor").unwrap();
    let mut items = a.ui.cfg.tiles();
    for slots in [8, 12, 16, 20, 24, 28] {
        for i in 0..160 {
            let pick = i % items.len();
            let dest = crate::layout::Tile {
                w: (i % 4 + 1) as i32,
                h: (i / 7 % 2 + 1) as i32,
                at: (i % 4) as i32 * slots,
            };
            let positions = crate::layout::arrange(
                &items.iter().map(|t| t.1).collect::<Vec<_>>(),
                slots,
                pick as i32,
                dest,
            )
            .unwrap();
            items[pick].1 = dest;
            let mut used = std::collections::HashSet::new();
            for ((_, t), pos) in items.iter_mut().zip(positions) {
                t.at = pos;
                assert_eq!(pos / slots, (pos + 4 * (t.h - 1)) / slots);
                for x in 0..t.w {
                    for y in 0..t.h {
                        assert!(used.insert(pos + 4 * y + x));
                    }
                }
            }
        }
    }
    writeln!(report, "PASS 960 tile arrangements").unwrap();
    let h = create("Проверка", true, false, false, false);
    let c = crate::paint::Canvas::new(120, 80, 1.);
    c.card(0, 0, 120, 80, 10, 0xff123456);
    assert!(present(h, &c, -16000, -16000, 0, 255, false));
    for (mode, status) in [("normal", 0), ("crash", 47), ("stall", 0)] {
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .arg(format!("--fixture-{mode}"))
            .arg(h.to_string())
            .spawn()
            .unwrap();
        let deadline = time() + 18000;
        let mut hidden = false;
        loop {
            pump(24);
            hidden |= !visible(h);
            if let Some(exit) = child.try_wait().unwrap() {
                assert_eq!(exit.code(), Some(status));
                break;
            }
            assert!(time() < deadline);
        }
        pump(1000);
        assert!(hidden && visible(h));
        writeln!(
            report,
            "PASS taskbar surrogate {mode}, hidden then restored"
        )
        .unwrap();
    }
    hide(h);
    Ok(0)
}
