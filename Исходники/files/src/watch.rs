//! One blocking change notification for the current local directory, no recursive walk.
use crate::{
    data::{send, Reply},
    win::{wide_os, H},
};
use std::{
    path::{Component, PathBuf, Prefix},
    sync::{mpsc::Sender, Arc},
};
#[link(name = "kernel32")]
extern "system" {
    fn CreateEventW(attr: H, manual: i32, signalled: i32, name: H) -> H;
    fn SetEvent(h: H) -> i32;
    fn WaitForMultipleObjects(n: u32, handles: *const H, all: i32, ms: u32) -> u32;
    fn FindFirstChangeNotificationW(path: *const u16, tree: i32, filter: u32) -> H;
    fn FindNextChangeNotification(h: H) -> i32;
    fn FindCloseChangeNotification(h: H) -> i32;
    fn CloseHandle(h: H) -> i32;
    fn GetDriveTypeW(root: *const u16) -> u32;
}
struct Event(H);
impl Drop for Event {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
pub struct Watch {
    cancel: Arc<Event>,
    pub path: PathBuf,
}
impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            SetEvent(self.cancel.0);
        }
    }
}
pub fn start(path: PathBuf, tx: Sender<Reply>, h: H, serial: u64) -> Option<Watch> {
    let Some(Component::Prefix(pre)) = path.components().next() else {
        return None;
    };
    if !matches!(pre.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)) {
        return None;
    }
    let event = unsafe { CreateEventW(0, 1, 0, 0) };
    if event == 0 {
        return None;
    }
    let cancel = Arc::new(Event(event));
    let stop = cancel.clone();
    let p = path.clone();
    std::thread::spawn(move || unsafe {
        let Some(root) = p.ancestors().last() else {
            return;
        };
        if !matches!(GetDriveTypeW(wide_os(root.as_os_str()).as_ptr()), 2 | 3 | 6) {
            return;
        }
        let change = FindFirstChangeNotificationW(wide_os(p.as_os_str()).as_ptr(), 0, 0x1f);
        if change == 0 || change == -1 {
            return;
        }
        let handles = [stop.0, change];
        while WaitForMultipleObjects(2, handles.as_ptr(), 0, u32::MAX) == 1 {
            let more = FindNextChangeNotification(change) != 0;
            send(&tx, h, Reply::Change(serial));
            if !more {
                break;
            }
        }
        FindCloseChangeNotification(change);
    });
    Some(Watch { cancel, path })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_entry_triggers_event() {
        let dir = std::env::temp_dir().join(format!(
            "pixel-notify-{}-{}",
            std::process::id(),
            crate::win::now()
        ));
        std::fs::create_dir(&dir).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let w = start(dir.clone(), tx, 0, 41).unwrap();
        let p = dir.join("Новый файл.txt");
        let mut got = false;
        for n in 0..30 {
            std::fs::write(&p, [n]).unwrap();
            if let Ok(Reply::Change(41)) = rx.recv_timeout(std::time::Duration::from_millis(100)) {
                got = true;
                break;
            }
        }
        drop(w);
        let _ = std::fs::remove_file(p);
        let _ = std::fs::remove_dir(dir);
        assert!(got);
    }
}
