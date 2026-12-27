mod associations;
mod bench;
mod bridge;
mod data;
#[cfg(test)]
mod dpi_tests;
mod input;
mod model;
mod ops;
mod paint;
mod routes;
pub mod typography;
mod ui;
mod watch;
mod win;
use model::App;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
static THEME: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
pub fn dispatch(profile: std::path::PathBuf) {
    let _ = THEME.set(profile.join("Pixel.settings"));
    let start = std::time::Instant::now();
    let arg = std::env::args_os().nth(1);
    let mode = arg
        .as_deref()
        .and_then(std::ffi::OsStr::to_str)
        .unwrap_or("");
    if mode == "--shell-worker" {
        std::process::exit(if bridge::worker().is_ok() { 0 } else { 3 });
    }
    if matches!(
        mode,
        "--enable-folders" | "--restore-folders" | "--check-folders"
    ) {
        let result = match mode {
            "--check-folders" => {
                if associations::active() {
                    Ok(())
                } else {
                    std::process::exit(10)
                }
            }
            _ => associations::change(mode == "--enable-folders"),
        };
        if let Err(e) = result {
            if let Ok(p) = associations::folder() {
                let _ = std::fs::write(p.join("last-error.txt"), e.to_string());
            }
            std::process::exit(12);
        }
        return;
    }
    let test = if mode == "--measure" {
        Some(bench::Bench::new())
    } else {
        None
    };
    let launch = if test.is_some() {
        routes::Launch::default()
    } else {
        let Some(launch) =
            routes::parse(std::env::args_os().skip(if mode == "--files" { 2 } else { 1 }))
        else {
            return;
        };
        if routes::forward(&launch) {
            return;
        }
        launch
    };
    if !paint::init() {
        std::process::exit(1);
    }
    win::run(launch, test, start);
}
pub use routes::CLASS as WINDOW_CLASS;
pub fn favorites() -> Vec<std::path::PathBuf> {
    data::Prefs::load().favorites
}
pub fn notify_style() {
    routes::notify_style();
}
pub fn active() -> bool {
    associations::active()
}
pub fn places() -> Vec<(String, std::path::PathBuf)> {
    let (tx, rx) = std::sync::mpsc::channel();
    data::places(tx, 0);
    while let Ok(r) = rx.recv_timeout(std::time::Duration::from_secs(3)) {
        if let data::Reply::Places(v) = r {
            return v.into_iter().map(|e| (e.name, e.path)).collect();
        }
    }
    vec![]
}
/// # Safety
/// lp must be the live LPARAM of a synchronous WM_COPYDATA message.
pub unsafe fn dock_path(lp: isize) -> Option<String> {
    let request = routes::decode(lp)?;
    if request.select.is_some() || request.settings {
        return None;
    }
    let path = request.path?;
    let text = path.to_str()?;
    if text.len() > 8192 || text.chars().any(|c| c.is_control() || c == '|' || c == '"') {
        return None;
    }
    match path.components().next()? {
        std::path::Component::Prefix(p)
            if matches!(
                p.kind(),
                std::path::Prefix::Disk(_)
                    | std::path::Prefix::UNC(..)
                    | std::path::Prefix::VerbatimDisk(_)
                    | std::path::Prefix::VerbatimUNC(..)
            ) =>
        {
            Some(text.into())
        }
        _ => None,
    }
}
pub fn is_request() -> bool {
    if std::env::args_os().nth(1).is_none()
        && std::env::current_exe()
            .ok()
            .is_some_and(|p| p.file_name() == Some(std::ffi::OsStr::new("Pixel Files.exe")))
    {
        return true;
    }
    std::env::args_os().nth(1).is_some_and(|s| {
        let a = s.to_string_lossy();
        matches!(
            a.as_ref(),
            "--files"
                | "--shell-worker"
                | "--enable-folders"
                | "--restore-folders"
                | "--check-folders"
                | "--measure"
                | "--folder"
                | "--select"
                | "--new-window"
        ) || a.to_ascii_lowercase().starts_with("/select,")
            || std::path::Path::new(&s).is_absolute()
    })
}
