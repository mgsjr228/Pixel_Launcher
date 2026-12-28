#![windows_subsystem = "windows"]
mod app;
mod catalog;
mod channel;
mod config;
mod dockflow;
#[cfg(test)]
mod dpi_tests;
mod input;
mod island;
mod layout;
mod login;
mod manager;
mod menus;
mod paint;
mod platform;
mod services;
mod settings;
mod shade;
mod shell;
mod shortcut;
mod start;
mod startdata;
mod suite;
#[path = "windows.rs"]
mod tasks;
mod update;
mod view;
static PROFILE: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn inspect(dir: &std::path::Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let text = std::fs::read_to_string(update::profile().join("Pixel.settings"))
        .unwrap_or_else(|_| config::Config::default().serialize(false));
    let cfg = config::Config::parse(&text, false).ok_or("profile")?;
    assert_eq!(
        cfg,
        config::Config::parse(&cfg.serialize(false), false).unwrap()
    );
    let count = cfg.pins.len();
    let mut cfg = cfg;
    crate::suite::migrate(&mut cfg);
    let mut ui = view::Ui::new(cfg);
    let items = catalog::enumerate();
    ui.apps.add(items);
    ui.apps.scan();
    ui.filter();
    let matched = ui
        .cfg
        .pins
        .iter()
        .filter(|id| ui.apps.catalog.contains(id))
        .count();
    let mut log = format!(
        "pins={count} shell-matches={matched} apps={} win-groups={}\n",
        ui.apps.catalog.len(),
        ui.apps.running.len()
    );
    let listed = ui.matches.len();
    let hidden = ui
        .apps
        .catalog
        .iter()
        .filter(|id| ui.apps.system(id))
        .count();
    let technical = ui
        .apps
        .catalog
        .iter()
        .filter(|id| id.to_ascii_lowercase().starts_with("microsoft"))
        .count();
    let duplicates = ui.apps.catalog.len().saturating_sub(listed + hidden);
    if ui.matches.iter().any(|v| ui.apps.system(v)) {
        return Err("Start filter".into());
    }
    log.push_str(&format!(
        "Start visible={listed} search-only={hidden} Microsoft-IDs={technical} duplicate-names={duplicates}\n"
    ));
    for i in 0..28 {
        let f = match i {
            19..=21 => {
                ui.startup.page = start::Page::All;
                ui.cfg.set("StartView", i as i32 - 19);
                ui.filter();
                ui.start()
            }
            22 => {
                ui.query = "Кальк".into();
                ui.filter();
                ui.startup.keyboard = true;
                ui.start()
            }
            23 => {
                ui.section = 4;
                ui.options()
            }
            24 => {
                ui.menu_id = "@power".into();
                ui.at = platform::Pt { x: 410, y: 600 };
                ui.menu()
            }
            25 => {
                ui.menu_id = "@user".into();
                ui.menu()
            }
            26 => {
                ui.menu_id = ui
                    .apps
                    .catalog
                    .iter()
                    .find(|id| !ui.apps.system(id) && *id != suite::FILES)
                    .cloned()
                    .unwrap_or_default();
                ui.startup.menu_start = true;
                ui.menu()
            }
            27 => {
                ui.query = "звук".into();
                ui.filter();
                ui.start()
            }
            18 => {
                ui.hub.tab = 4;
                ui.hub_frame()
            }
            9 => ui.capsule(),
            10..=13 => {
                ui.hub.tab = i - 10;
                ui.hub_frame()
            }
            14 => {
                ui.section = 8;
                ui.options()
            }
            15 => {
                ui.section = 9;
                ui.options()
            }
            16 => ui.board(),
            17 => {
                ui.cfg.set("HideBar", 0);
                ui.bar()
            }
            0 => ui.dock(),
            1 => ui.shade(),
            2 => ui.start(),
            3 => ui.bar(),
            4 => ui.clock(),
            5 => ui.options(),
            7 => {
                ui.editing = true;
                ui.shade()
            }
            8 => {
                ui.menu_id = ui.cfg.pins.first().cloned().unwrap_or_default();
                ui.menu()
            }
            _ => {
                ui.section = 7;
                ui.options()
            }
        };
        f.c.flush();
        let ok = f.c.png(&dir.join(format!("{i}.png")));
        log.push_str(&format!("{i} {}x{} {ok}\n", f.c.w, f.c.h));
    }
    std::fs::write(dir.join("log.txt"), log).map_err(|e| e.to_string())?;
    Ok(())
}
#[cfg(feature = "qa")]
mod qa;
fn boot() -> Result<i32, String> {
    use platform::*;
    use std::{env, fs};
    let exe = env::current_exe().map_err(|e| e.to_string())?;
    let base = exe.parent().ok_or("Не найдена папка запуска")?;
    let portable = cfg!(feature = "qa") || base.join("Pixel.portable").exists();
    let dir = if portable {
        base.to_path_buf()
    } else {
        std::path::PathBuf::from(env::var_os("LOCALAPPDATA").ok_or("Нет папки LocalAppData")?)
            .join("Pixel Desktop")
    };
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let _ = PROFILE.set(dir.clone());
    let args = env::args().skip(1).collect::<Vec<_>>();
    let arg = args.first().map(String::as_str).unwrap_or_default();
    if let Some(v) = arg.strip_prefix("--updated-from=") {
        update::cleanup(&exe, &dir, v);
    }
    match arg {
        "--watch-tray" => {
            if let Some(token) = args.get(1).and_then(|v| v.parse().ok()) {
                shell::watch(token);
            }
            return Ok(0);
        }
        "--restore" => {
            message(if shell::recover(true) {
                "Скрытие панели Windows выключено."
            } else {
                "Не удалось подтвердить восстановление панели."
            });
            return Ok(0);
        }
        "--apply" => return update::worker(&exe, &dir, false),
        "--apply-test" if portable => return update::worker(&exe, &dir, true),
        "--test-update" if portable => {
            return Ok(match update::start(&exe, &dir, true) {
                Ok(true) => 0,
                Ok(false) => 10,
                Err(_) => 11,
            })
        }
        _ => {}
    }
    unsafe {
        RoInitialize(0);
    }
    if !paint::init() {
        return Err("Не удалось запустить GDI+".into());
    }
    if arg == "--self-test" {
        if args.get(1).is_some_and(|v| v != view::VERSION) {
            return Ok(71);
        }
        let c = paint::Canvas::new(90, 90, 1.);
        c.logo(45, 45, 42, paint::Palette::new(&Default::default()));
        c.flush();
        return Ok(0);
    }
    if arg == "--inspect" && portable {
        inspect(&dir.join("shots"))?;
        return Ok(0);
    }
    #[cfg(feature = "qa")]
    return qa::exercise(&dir, arg);
    #[cfg(not(feature = "qa"))]
    {
        let name = wide(DOCK_MUTEX);
        let mutex = unsafe { CreateMutexW(0, 0, name.as_ptr()) };
        let exists = unsafe { GetLastError() } == 183;
        if mutex == 0 {
            return Err("Не удалось проверить уже запущенную версию".into());
        }
        if exists {
            unsafe {
                CloseHandle(mutex);
            }
            // Sign-in stays silent. Setup must never confuse a collision with a
            // successful first frame. Do not send the old settings event to
            // another version or to a portable copy with a different profile.
            if arg == "--login" {
                return Ok(0);
            }
            if arg == "--installed" {
                return Ok(BUSY_EXIT);
            }
            if !dock_window(None)
                .is_some_and(|h| info(pid(h)).0.eq_ignore_ascii_case(&exe.to_string_lossy()))
            {
                message(OTHER_DOCK);
                return Ok(BUSY_EXIT);
            }
        }
        let signal = unsafe {
            CreateEventW(
                0,
                0,
                0,
                wide("Local\\PixelDesktop.Options.23d31aa8.Desktop22").as_ptr(),
            )
        };
        if exists {
            unsafe {
                SetEvent(signal);
                CloseHandle(signal);
            }
            return Ok(0);
        }
        shell::recover(false);
        if arg != "--skip-update"
            && !dir.join("Pixel.update-error").exists()
            && dir.join("Pixel.pending").exists()
        {
            match update::install() {
                1 => return Ok(0),
                -1 => {
                    let _ = fs::write(dir.join("Pixel.update-error"), "Пакет повреждён.");
                }
                _ => {}
            }
        }
        let mut app = app::App::new(signal, false);
        app.installing = arg == "--installed" && !portable && app.first;
        app.start(arg == "--settings");
        if app.close {
            return Err("Windows не удалось отобразить док Pixel Launcher.".into());
        }
        if arg == "--enable-login" && !app.close && visible(app.hwnd[view::DOCK]) {
            app.set_login(true);
        }
        app.run();
        drop(app);
        unsafe {
            CloseHandle(signal);
            CloseHandle(mutex);
        }
        Ok(0)
    }
}
fn main() {
    let args: Vec<_> = std::env::args_os().collect();
    let quiet = args
        .iter()
        .any(|a| a == "--self-test" || a == "--watch-tray" || a == "--inspect");
    if pixel_files::is_request() {
        let base = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .to_owned();
        let profile = if base.join("Pixel.portable").exists() {
            base
        } else {
            let local =
                std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default());
            let path = base.join("Desktop.path");
            std::fs::read_to_string(path)
                .ok()
                .map(std::path::PathBuf::from)
                .filter(|p| p.is_absolute() && p.join("Pixel.portable").is_file())
                .unwrap_or_else(|| local.join("Pixel Desktop"))
        };
        pixel_files::dispatch(profile);
        return;
    }
    let code = match boot() {
        Ok(n) => n,
        Err(msg) => {
            if !quiet && !cfg!(feature = "qa") {
                platform::message(&msg);
            }
            if let Some(p) = PROFILE.get() {
                let _ = std::fs::write(p.join("diagnostic.log"), msg);
            }
            70
        }
    };
    std::process::exit(code);
}
