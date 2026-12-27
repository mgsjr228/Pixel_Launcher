use crate::{
    model::{App, Focus},
    wide,
    win::{wide_os, H},
};
use std::{
    ffi::{OsStr, OsString},
    os::windows::ffi::OsStringExt,
    path::PathBuf,
};
pub const CLASS: &str = if cfg!(feature = "qa") {
    "PixelFiles.Window.2.QA"
} else {
    "PixelFiles.Window.2"
};
#[derive(Default, Debug, Clone, PartialEq)]
pub struct Launch {
    pub path: Option<PathBuf>,
    pub select: Option<OsString>,
    pub separate: bool,
    pub settings: bool,
}
pub fn parse(mut args: impl Iterator<Item = OsString>) -> Option<Launch> {
    let mut launch = Launch::default();
    let mut arg = args.next();
    if arg.as_deref() == Some(OsStr::new("--new-window")) {
        launch.separate = true;
        arg = args.next();
    }
    let Some(v) = arg else {
        return Some(launch);
    };
    let s = v.to_string_lossy();
    if s == "--settings" {
        launch.settings = true;
        return Some(launch);
    }
    let select = s == "--select"
        || s.eq_ignore_ascii_case("/select,")
        || s.to_ascii_lowercase().starts_with("/select,");
    let path = if s == "--folder" || s == "--select" || s.eq_ignore_ascii_case("/select,") {
        PathBuf::from(args.next()?)
    } else if select {
        PathBuf::from(s[8..].trim().trim_matches('"'))
    } else if s.starts_with("--") {
        return None;
    } else {
        PathBuf::from(v)
    };
    let p = std::path::absolute(path).ok()?;
    if select {
        launch.select = p.file_name().map(|n| n.to_os_string());
        launch.path = Some(p.parent()?.to_path_buf());
    } else {
        launch.path = Some(p);
    }
    Some(launch)
}
#[repr(C)]
struct Packet {
    kind: usize,
    len: u32,
    data: *const u16,
}
#[link(name = "user32")]
extern "system" {
    fn FindWindowW(class: *const u16, title: *const u16) -> H;
    fn SendMessageTimeoutW(
        h: H,
        m: u32,
        w: usize,
        l: H,
        flags: u32,
        ms: u32,
        result: &mut usize,
    ) -> H;
    fn ShowWindowAsync(h: H, mode: i32) -> i32;
    fn SetForegroundWindow(h: H) -> i32;
    fn SetWindowTextW(h: H, s: *const u16) -> i32;
    fn IsIconic(h: H) -> i32;
    fn RegisterHotKey(h: H, id: i32, modifiers: u32, key: u32) -> i32;
    fn UnregisterHotKey(h: H, id: i32) -> i32;
}
pub fn shortcut(h: H, on: bool) -> bool {
    unsafe {
        if on {
            RegisterHotKey(h, 84, 0x4003, 0x45) != 0
        } else {
            UnregisterHotKey(h, 84);
            false
        }
    }
}
pub fn raise(h: H) {
    unsafe {
        if IsIconic(h) != 0 {
            ShowWindowAsync(h, 9);
        }
        SetForegroundWindow(h);
    }
}
pub fn title(h: H, path: Option<&std::path::Path>) {
    let s = path.map_or_else(
        || "Pixel Files".into(),
        |p| format!("{} — Pixel Files", crate::data::display(p)),
    );
    unsafe {
        SetWindowTextW(h, wide(&s).as_ptr());
    }
}
unsafe fn dock_handle() -> H {
    for title in ["Pixel Launcher · Док", "Pixel Desktop 5.0 · Док"] {
        let h = FindWindowW(wide("PixelDesktop.Native5").as_ptr(), wide(title).as_ptr());
        if h != 0 {
            return h;
        }
    }
    0
}
pub fn progress(sender: H, phase: isize, pct: u32) {
    unsafe {
        let h = dock_handle();
        if h != 0 {
            crate::win::PostMessageW(
                h,
                0x8054,
                sender as usize,
                phase * 256 + pct.min(100) as isize,
            );
        }
    }
}
pub fn pin(sender: H, path: &std::path::Path) -> bool {
    if !path.is_absolute() {
        return false;
    }
    unsafe {
        let h = dock_handle();
        #[cfg(feature = "qa")]
        let h = if let Some(value) = std::env::var("PIXEL_CHECK_DOCK")
            .ok()
            .and_then(|s| s.parse::<H>().ok())
        {
            value
        } else {
            h
        };
        if h == 0 {
            return false;
        }
        let v = wide_os(path.as_os_str());
        let packet = Packet {
            kind: 0x504601,
            len: (v.len() * 2) as u32,
            data: v.as_ptr(),
        };
        let mut answer = 0;
        SendMessageTimeoutW(
            h,
            0x4a,
            sender as usize,
            &packet as *const _ as H,
            0x22,
            550,
            &mut answer,
        ) != 0
            && answer == 1
    }
}
pub fn forward(launch: &Launch) -> bool {
    if launch.separate {
        return false;
    }
    let h = unsafe { FindWindowW(wide(CLASS).as_ptr(), std::ptr::null()) };
    if h == 0 {
        return false;
    }
    let mut kind = 0x504601;
    let mut path = launch.path.clone().unwrap_or_default();
    if let Some(name) = &launch.select {
        path.push(name);
        kind += 1;
    }
    if launch.settings {
        kind += 2;
    }
    let v = wide_os(path.as_os_str());
    let packet = Packet {
        kind,
        len: (v.len() * 2) as u32,
        data: v.as_ptr(),
    };
    let mut answer = 0;
    let ok = unsafe {
        SendMessageTimeoutW(h, 0x4a, 0, &packet as *const _ as H, 0x22, 900, &mut answer) != 0
            && answer == 1
    };
    if ok {
        raise(h);
    }
    ok
}
pub unsafe fn decode(lp: H) -> Option<Launch> {
    if lp == 0 {
        return None;
    }
    let p = &*(lp as *const Packet);
    if !(0x504601..=0x504603).contains(&p.kind)
        || p.len < 2
        || p.len > 65536
        || p.len % 2 != 0
        || p.data.is_null()
    {
        return None;
    }
    let data = std::slice::from_raw_parts(p.data, p.len as usize / 2);
    let data = data.strip_suffix(&[0])?;
    if data.contains(&0) {
        return None;
    }
    if p.kind == 0x504603 {
        return Some(Launch {
            settings: true,
            ..Default::default()
        });
    }
    if data.is_empty() {
        return Some(Launch::default());
    }
    let path = OsString::from_wide(data);
    if !std::path::Path::new(&path).is_absolute() {
        return None;
    }
    parse(
        [
            if p.kind == 0x504602 {
                "--select".into()
            } else {
                "--folder".into()
            },
            path,
        ]
        .into_iter(),
    )
}
impl App {
    pub fn adopt(&mut self, launch: Launch) -> bool {
        if self.modal.is_some()
            || self.testing
            || self.dragging
            || self.editing()
            || self.pressed != crate::model::A::None
        {
            return false;
        }
        if launch.settings {
            self.settings_tab = 2;
            self.settings();
            return true;
        }
        if self.prefs.separate {
            return false;
        }
        if let Some(i) = self.tabs.iter().position(|t| t.path == launch.path) {
            if self.tab == i
                && launch.select.is_none()
                && self.current().query.is_empty()
                && self.error.is_empty()
            {
                return true;
            }
            self.stash();
            self.tab = i;
            self.cur().query.clear();
            self.load_tab();
        } else if self.tabs.len() < 24 {
            self.new_tab(launch.path);
        } else {
            return false;
        }
        self.focus = Focus::List;
        self.reveal = launch.select;
        true
    }
    pub fn separate_window(&self, path: Option<PathBuf>) {
        if let Ok(exe) = std::env::current_exe() {
            let mut cmd = std::process::Command::new(exe);
            cmd.arg("--new-window");
            if let Some(path) = path {
                cmd.arg(path);
            }
            let _ = cmd.spawn();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn read(a: &[&str]) -> Launch {
        parse(a.iter().copied().map(Into::into)).unwrap()
    }
    #[test]
    fn drive_and_selection() {
        assert_eq!(
            read(&["--folder", r"C:\\."]).path.unwrap(),
            PathBuf::from(r"C:\")
        );
        assert_eq!(
            read(&["--folder", r"D:\Мои документы\."]).path.unwrap(),
            PathBuf::from(r"D:\Мои документы")
        );
        let target = read(&["--select", r"C:\Фото\🦀.jpg"]);
        assert_eq!(target.path.unwrap(), PathBuf::from(r"C:\Фото"));
        assert_eq!(target.select.unwrap(), "🦀.jpg");
    }
}
pub fn notify_style() {
    notify_windows(0, 0x8321);
}
pub fn notify_windows(skip: H, msg: u32) {
    #[link(name = "user32")]
    extern "system" {
        fn FindWindowExW(p: H, last: H, c: *const u16, t: H) -> H;
        fn PostMessageW(h: H, m: u32, w: usize, l: H) -> i32;
    }
    let mut h = 0;
    let class = wide(CLASS);
    for _ in 0..64 {
        unsafe {
            h = FindWindowExW(0, h, class.as_ptr(), 0);
            if h == 0 {
                break;
            }
            if h != skip {
                PostMessageW(h, msg, 0, 0);
            }
        }
    }
}
