//! One executable. Shell workers and file windows use their own message loops.
use crate::{
    catalog::{Entry, Win},
    config::Config,
    update::profile,
};
use std::{
    path::{Path, PathBuf},
    process::Command,
};
pub const FILES: &str = "Pixel.Files";
pub fn entry() -> Entry {
    Entry::new(FILES, "Pixel Files", "", "pixel:files")
}
pub fn migrate(p: &mut Config) {
    if p.other.iter().any(|s| s == "suite=5") {
        return;
    }
    p.other.push("suite=5".into());
    if !p.pins.iter().any(|id| id == FILES) {
        // Keep the Windows Explorer shortcut in place for existing profiles.
        let at = p
            .pins
            .iter()
            .position(|id| id == "Microsoft.Windows.Explorer")
            .unwrap_or(0);
        p.pins.insert(at, FILES.into());
    }
}
pub fn badge(windows: &[Win]) -> Option<u32> {
    windows
        .iter()
        .filter_map(|w| {
            w.title
                .trim_start()
                .strip_prefix('(')?
                .split_once(')')?
                .0
                .parse::<u32>()
                .ok()
        })
        .filter(|n| *n > 0)
        .max()
}
pub fn command(mode: usize, p: Option<&Path>) -> std::io::Result<Command> {
    let mut c = Command::new(std::env::current_exe()?);
    c.arg("--files");
    if mode == 1 {
        c.arg("--new-window");
    }
    if mode == 2 {
        c.arg("--settings");
    } else if let Some(dir) = p {
        if !dir.is_absolute() {
            return Err(std::io::ErrorKind::InvalidInput.into());
        }
        c.arg("--folder").arg(dir);
    }
    Ok(c)
}
impl crate::app::App {
    pub fn launch_files(&mut self, mode: usize, path: Option<PathBuf>) {
        self.dismiss();
        if self.save_at > 0 {
            self.save();
        }
        let idx = match mode {
            0 => self.ui.cfg.p("FilesHome"),
            3 => 1,
            _ => 0,
        };
        let path = path.or_else(|| {
            if idx > 0 {
                self.ui.hub.places.get(idx as usize).map(|f| f.1.clone())
            } else {
                None
            }
        });
        #[cfg(feature = "qa")]
        if self.qa {
            let dir = profile();
            let child = command(1, Some(&dir))
                .unwrap()
                .env("PIXEL_CHECK_DOCK", self.hwnd[crate::view::DOCK].to_string())
                .spawn()
                .unwrap();
            crate::qa::FILE_CHILD.with_borrow_mut(|v| *v = Some(child));
            return;
        }
        if command(mode, path.as_deref())
            .and_then(|mut c| c.spawn())
            .is_err()
        {
            self.toast("Не удалось открыть Pixel Files");
        }
    }
    pub fn old_profile(&mut self, old: bool) {
        let file = profile().join(if old {
            "Pixel.4.backup"
        } else {
            "Pixel.previous.backup"
        });
        if let Some(mut cfg) = std::fs::read_to_string(file)
            .ok()
            .and_then(|s| Config::parse(&s, false))
        {
            migrate(&mut cfg);
            for id in &cfg.pins {
                self.ui.apps.ensure(id);
            }
            self.ui.hex = format!("#{:06X}", cfg.accent & 0xffffff);
            self.ui.cfg = cfg;
            self.ui.page = 0;
            self.ui.offset = 0;
            self.ui.undo.clear();
            self.changed("all");
            self.toast("Цвета и закрепления загружены");
        } else {
            self.toast("Профиль недоступен");
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_pins() {
        let mut p = Config::default();
        p.pins = vec!["a".into(), "Microsoft.Windows.Explorer".into(), "b".into()];
        migrate(&mut p);
        migrate(&mut p);
        assert_eq!(p.pins, ["a", FILES, "Microsoft.Windows.Explorer", "b"]);
        assert_eq!(Config::parse(&p.serialize(false), false).unwrap(), p);
    }
    #[test]
    fn routes() {
        let c = command(1, Some(Path::new(r"C:\Моя папка"))).unwrap();
        assert_eq!(
            c.get_args().collect::<Vec<_>>(),
            ["--files", "--new-window", "--folder", r"C:\Моя папка"]
        );
        assert!(command(0, Some(Path::new("relative"))).is_err());
    }
    #[test]
    fn badge_only_title_prefix() {
        let w = |s: &str| Win {
            title: s.into(),
            ..Default::default()
        };
        assert_eq!(badge(&[w("Video (20)"), w("(12) Почта")]), Some(12));
    }
}
