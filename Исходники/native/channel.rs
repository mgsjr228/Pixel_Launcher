use crate::{
    config::write,
    update::{profile, verify},
    wide,
};
use std::{
    fs,
    sync::mpsc::{channel, Receiver},
    time::{SystemTime, UNIX_EPOCH},
};
use windows::{
    core::{w, PCWSTR},
    Win32::Networking::WinHttp::*,
};
pub fn valid(s: &str) -> bool {
    let Some((user, name)) = s.split_once('/') else {
        return false;
    };
    (1..=39).contains(&user.len())
        && !user.starts_with('-')
        && !user.ends_with('-')
        && user.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        && (1..=100).contains(&name.len())
        && !matches!(name, "." | "..")
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
        && !name.to_lowercase().ends_with(".git")
}
fn ticks() -> i64 {
    621355968000000000
        + SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64
            * 10000
}
struct Http(*mut std::ffi::c_void);
impl Drop for Http {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}
fn fetch(repo: &str) -> Option<Vec<u8>> {
    if !valid(repo) {
        return None;
    }
    unsafe {
        let nil = PCWSTR::null();
        let sess = Http(WinHttpOpen(
            w!("PixelLauncher/5.1"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            nil,
            nil,
            0,
        ));
        WinHttpSetTimeouts(sess.0, 10000, 12000, 12000, 15000).ok()?;
        let mut url =
            format!("https://github.com/{repo}/releases/latest/download/PixelDesktop.update");
        for _ in 0..5 {
            let (host, path) = url.strip_prefix("https://")?.split_once('/')?;
            if !(host == "github.com" || host.ends_with(".githubusercontent.com"))
                || !host
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b".-".contains(&c))
            {
                return None;
            }
            let conn = Http(WinHttpConnect(sess.0, PCWSTR(wide(host).as_ptr()), 443, 0));
            let req = Http(WinHttpOpenRequest(
                conn.0,
                w!("GET"),
                PCWSTR(wide(&format!("/{path}")).as_ptr()),
                nil,
                nil,
                std::ptr::null(),
                WINHTTP_FLAG_SECURE,
            ));
            WinHttpSetOption(
                Some(req.0),
                WINHTTP_OPTION_REDIRECT_POLICY,
                Some(&0u32.to_le_bytes()),
            )
            .ok()?;
            WinHttpSendRequest(req.0, None, None, 0, 0, 0).ok()?;
            WinHttpReceiveResponse(req.0, std::ptr::null_mut()).ok()?;
            let mut status = 0u32;
            WinHttpQueryHeaders(
                req.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                nil,
                Some((&mut status as *mut u32).cast()),
                &mut 4,
                std::ptr::null_mut(),
            )
            .ok()?;
            if (300..400).contains(&status) {
                let mut buf = [0u16; 8192];
                let mut size = 16384;
                WinHttpQueryHeaders(
                    req.0,
                    WINHTTP_QUERY_LOCATION,
                    nil,
                    Some(buf.as_mut_ptr().cast()),
                    &mut size,
                    std::ptr::null_mut(),
                )
                .ok()?;
                url = crate::platform::from_buf(&buf);
                continue;
            }
            if status != 200 {
                return None;
            }
            let mut out = vec![];
            let mut buf = [0u8; 32768];
            let mut read = 0;
            loop {
                WinHttpReadData(req.0, buf.as_mut_ptr().cast(), 32768, &mut read).ok()?;
                if read == 0 {
                    return Some(out);
                }
                if out.len() + read as usize > 16 * 1024 * 1024 {
                    return None;
                }
                out.extend_from_slice(&buf[..read as usize]);
            }
        }
        None
    }
}
#[derive(Default)]
pub struct Channel {
    pub repo: String,
    pub auto: bool,
    pub status: String,
    pub loaded: Option<Vec<u8>>,
    pub busy: Option<Receiver<Option<Vec<u8>>>>,
    last: i64,
}
impl Channel {
    pub fn load() -> Self {
        let mut ch = Self::default();
        let default = include_str!("../release/Repository.txt")
            .trim_start_matches('\u{feff}')
            .trim();
        let file = fs::read_to_string(profile().join("Pixel.updates")).unwrap_or_default();
        let mut s = file.trim_start_matches('\u{feff}').lines();
        let repo = s.next().unwrap_or(default);
        if valid(repo) {
            ch.repo = repo.into();
        }
        ch.auto = s.next() == Some("1");
        ch.last = s.next().and_then(|t| t.parse().ok()).unwrap_or(0);
        ch.status = if profile().join("Pixel.update-error").exists() {
            "Не удалось установить обновление."
        } else if Self::pending() {
            "Установка при следующем запуске."
        } else if ch.repo.is_empty() {
            "Укажите репозиторий для проверки."
        } else {
            "Готово к проверке."
        }
        .into();
        ch
    }
    pub fn pending() -> bool {
        profile().join("Pixel.pending").exists()
    }
    fn save(&mut self) {
        if write(
            &profile().join("Pixel.updates"),
            format!("{}\n{}\n{}", self.repo, self.auto as i32, self.last).as_bytes(),
        )
        .is_err()
        {
            self.status = "Не удалось сохранить параметры".into();
        }
    }
    pub fn configure(&mut self, repo: &str, auto: bool) {
        let s = repo
            .trim()
            .trim_start_matches("https://github.com/")
            .trim_end_matches('/');
        if !s.is_empty() && !valid(s) {
            self.status = "Укажите владельца и репозиторий через /".into();
            return;
        }
        if s != self.repo || auto != self.auto {
            if Self::pending() && fs::remove_file(profile().join("Pixel.pending")).is_err() {
                self.status = "Обновление не отменено".into();
                return;
            }
            self.busy = None;
            self.loaded = None;
            self.last = 0;
        }
        self.repo = s.into();
        self.auto = auto;
        self.save();
        self.status = if s.is_empty() {
            "Укажите репозиторий для проверки."
        } else {
            "Параметры сохранены."
        }
        .into();
    }
    pub fn check(&mut self) {
        if self.busy.is_some() {
            return;
        }
        if Self::pending() {
            if fs::remove_file(profile().join("Pixel.pending")).is_ok() {
                self.status = "Установка отменена.".into();
            }
            return;
        }
        if let Some(bytes) = self.loaded.take() {
            self.stage(bytes);
            return;
        }
        if !valid(&self.repo) {
            self.status = "Сначала сохраните адрес репозитория.".into();
            return;
        }
        let (tx, rx) = channel();
        self.busy = Some(rx);
        self.status = "Получаем подписанный пакет с GitHub…".into();
        let r = self.repo.clone();
        self.last = ticks();
        self.save();
        std::thread::spawn(move || {
            let _ = tx.send(fetch(&r));
        });
    }
    fn stage(&mut self, b: Vec<u8>) {
        if unsafe { verify(b.as_ptr(), b.len() as i32) } > 0
            && write(&profile().join("Pixel.pending"), &b).is_ok()
        {
            let _ = fs::remove_file(profile().join("Pixel.update-error"));
            self.status = "Установка при следующем запуске.".into();
        } else {
            self.status = "Ошибка записи обновления.".into();
        }
    }
    pub fn poll(&mut self) -> bool {
        if let Some(data) = self.busy.as_ref().and_then(|r| r.try_recv().ok()) {
            self.busy = None;
            if let Some(b) = data {
                let n = unsafe { verify(b.as_ptr(), b.len() as i32) };
                let current = env!("CARGO_PKG_VERSION")
                    .split('.')
                    .fold(0i64, |n, v| (n << 16) + v.parse::<i64>().unwrap());
                if n > current {
                    if self.auto {
                        self.stage(b);
                    } else {
                        self.loaded = Some(b);
                        self.status = format!(
                            "Доступна версия {}.{}.{}",
                            n >> 32,
                            n >> 16 & 65535,
                            n & 65535
                        );
                    }
                } else {
                    self.status = if n == 0 {
                        "Пакет отклонён. Проверьте подпись."
                    } else {
                        "У вас последняя версия."
                    }
                    .into();
                }
            } else {
                self.status = "Сеть или файл релиза недоступны.".into();
            }
            return true;
        }
        if self.auto
            && self.busy.is_none()
            && self.loaded.is_none()
            && valid(&self.repo)
            && !Self::pending()
            && ticks().saturating_sub(self.last) >= 864000000000
        {
            self.check();
            return true;
        }
        false
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sources() {
        assert!(valid("owner/pixel-desktop"));
        for x in [
            "",
            "owner/..",
            "ftp://owner/repo",
            "owner/repo/file",
            "root/x?1",
        ] {
            assert!(!valid(x));
        }
    }
}
