//! Publisher-authenticated updates. Only run on explicit startup, before the
//! taskbar lease. The application can always start offline.
use std::os::windows::fs::OpenOptionsExt;
use std::{
    env, fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

const KEY: &[u8] = include_bytes!("../release/publisher.blob");
const MAX: usize = 16 * 1024 * 1024;
const SIGNATURE: usize = 384;
const HEADER: usize = 14;
const MAGIC: &[u8] = b"Pixel3U!";
type Handle = usize;
#[link(name = "advapi32")]
extern "system" {
    fn CryptAcquireContextW(
        h: *mut Handle,
        container: *const u16,
        provider: *const u16,
        kind: u32,
        flags: u32,
    ) -> i32;
    fn CryptImportKey(
        h: Handle,
        blob: *const u8,
        size: u32,
        parent: Handle,
        flags: u32,
        key: *mut Handle,
    ) -> i32;
    fn CryptCreateHash(h: Handle, alg: u32, key: Handle, flags: u32, hash: *mut Handle) -> i32;
    fn CryptHashData(hash: Handle, bytes: *const u8, size: u32, flags: u32) -> i32;
    fn CryptVerifySignatureW(
        hash: Handle,
        signature: *const u8,
        size: u32,
        key: Handle,
        description: *const u16,
        flags: u32,
    ) -> i32;
    fn CryptDestroyHash(hash: Handle) -> i32;
    fn CryptDestroyKey(key: Handle) -> i32;
    fn CryptReleaseContext(h: Handle, flags: u32) -> i32;
}
fn signed(body: &[u8], signature: &[u8]) -> bool {
    let (mut provider, mut key, mut hash) = (0, 0, 0);
    // CryptoAPI uses little-endian RSA signatures. The wire format is standard
    // big-endian PKCS#1 v1.5 SHA-256, as produced by RSACryptoServiceProvider.
    let sig: Vec<_> = signature.iter().rev().copied().collect();
    let nil = std::ptr::null();
    unsafe {
        let ok = CryptAcquireContextW(&mut provider, nil, nil, 24, 0xf0000000) != 0
            && CryptImportKey(provider, KEY.as_ptr(), KEY.len() as u32, 0, 0, &mut key) != 0
            && CryptCreateHash(provider, 0x800c, 0, 0, &mut hash) != 0
            && CryptHashData(hash, body.as_ptr(), body.len() as u32, 0) != 0
            && CryptVerifySignatureW(hash, sig.as_ptr(), sig.len() as u32, key, nil, 0) != 0;
        if hash != 0 {
            CryptDestroyHash(hash);
        }
        if key != 0 {
            CryptDestroyKey(key);
        }
        if provider != 0 {
            CryptReleaseContext(provider, 0);
        }
        ok
    }
}
fn parse(bytes: &[u8]) -> Option<([u16; 3], &[u8])> {
    if !(HEADER + SIGNATURE + 2..=MAX).contains(&bytes.len()) || !bytes.starts_with(MAGIC) {
        return None;
    }
    let (body, sig) = bytes.split_at(bytes.len() - SIGNATURE);
    if !body[HEADER..].starts_with(b"MZ") || !signed(body, sig) {
        return None;
    }
    let read = |i: usize| u16::from_le_bytes([body[i], body[i + 1]]);
    Some(([read(8), read(10), read(12)], &body[HEADER..]))
}
pub unsafe extern "system" fn verify(data: *const u8, n: i32) -> i64 {
    if data.is_null() || n <= 0 || n as usize > MAX {
        return 0;
    }
    match parse(std::slice::from_raw_parts(data, n as usize)) {
        Some(([a, b, c], _)) => ((a as i64) << 32) | ((b as i64) << 16) | c as i64,
        None => 0,
    }
}
fn current() -> [u16; 3] {
    [
        env!("CARGO_PKG_VERSION_MAJOR").parse().unwrap(),
        env!("CARGO_PKG_VERSION_MINOR").parse().unwrap(),
        env!("CARGO_PKG_VERSION_PATCH").parse().unwrap(),
    ]
}
fn read(path: &Path) -> io::Result<Vec<u8>> {
    let mut buf = Vec::new();
    fs::File::open(path)?
        .take(MAX as u64 + 1)
        .read_to_end(&mut buf)?;
    if buf.len() > MAX {
        return Err(io::Error::other("Превышен размер пакета"));
    }
    Ok(buf)
}
fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut full = path.as_os_str().to_owned();
    full.push(suffix);
    PathBuf::from(full)
}
fn write_checked(path: &Path, data: &[u8]) -> io::Result<fs::File> {
    let mut f = fs::File::create_new(path)?;
    f.write_all(data)?;
    f.sync_all()?;
    drop(f);
    let hold = fs::OpenOptions::new().read(true).share_mode(1).open(path)?;
    if read(path)? != data {
        return Err(io::Error::other("Ошибка записи"));
    }
    Ok(hold)
}
fn test_binary(path: &Path, version: [u16; 3]) -> io::Result<()> {
    let [a, b, c] = version;
    let mut child = Command::new(path)
        .args(["--self-test", &format!("{a}.{b}.{c}")])
        .stdin(Stdio::null())
        .spawn()?;
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(20) {
        if let Some(status) = child.try_wait()? {
            if status.success() {
                return Ok(());
            }
            break;
        }
        std::thread::sleep(Duration::from_millis(80));
    }
    Err(io::Error::other("Новая версия не прошла самопроверку"))
}

// The updater is a short-lived copy of THIS binary. It can target only its
// sibling of the same name and bytes, never an arbitrary path from arguments.
fn apply(exe: &Path, profile: &Path, dry_run: bool) -> io::Result<()> {
    let name = exe
        .file_name()
        .and_then(|s| s.to_str())
        .and_then(|s| s.strip_suffix(concat!(".", env!("CARGO_PKG_VERSION"), ".pixel-apply.exe")))
        .ok_or(io::ErrorKind::InvalidInput)?;
    let original = exe.with_file_name(name);
    let old = read(exe)?;
    if read(&original)? != old {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let package = profile.join("Pixel.pending");
    let bytes = read(&package)?;
    let (version, new) = parse(&bytes)
        .filter(|(v, _)| *v > current())
        .ok_or(io::ErrorKind::InvalidData)?;
    let tmp = sibling(&original, &format!(".{}.new.exe", std::process::id()));
    let hold = write_checked(&tmp, new)?;
    let test = test_binary(&tmp, version);
    drop(hold);
    if test.is_err() {
        let _ = fs::remove_file(tmp);
        return test;
    }
    let backup = profile.join(format!("Pixel-{}.previous", env!("CARGO_PKG_VERSION")));
    if backup.exists() {
        if read(&backup)? != old {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
    } else {
        drop(write_checked(&backup, &old)?);
    }
    // Wait for the original image to be released. Replace in one same-volume
    // operation so a power loss cannot leave the launcher path missing.
    let start = Instant::now();
    loop {
        if read(&original)? != old || read(&tmp)? != new {
            return Err(io::ErrorKind::InvalidData.into());
        }
        match fs::rename(&tmp, &original) {
            Ok(()) => break,
            Err(e) if start.elapsed() > Duration::from_secs(10) => {
                let _ = fs::remove_file(&tmp);
                return Err(e);
            }
            Err(_) => std::thread::sleep(Duration::from_millis(125)),
        }
    }
    if !dry_run {
        if let Err(err) = Command::new(&original)
            .arg(concat!("--updated-from=", env!("CARGO_PKG_VERSION")))
            .spawn()
        {
            drop(write_checked(&tmp, &old)?);
            fs::rename(&tmp, &original)?;
            return Err(err);
        }
    }
    let _ = fs::remove_file(&package);
    Ok(())
}
pub fn worker(exe: &Path, profile: &Path, dry_run: bool) -> Result<i32, String> {
    match apply(exe, profile, dry_run) {
        Ok(()) => Ok(0),
        Err(err) => {
            let _ = fs::write(
                profile.join("Pixel.update-error"),
                "Ошибка установки. Повторите проверку.",
            );
            if !dry_run {
                if let Some(name) = exe.file_name().and_then(|s| s.to_str()).and_then(|s| {
                    s.strip_suffix(concat!(".", env!("CARGO_PKG_VERSION"), ".pixel-apply.exe"))
                }) {
                    let path = exe.with_file_name(name);
                    if let (Ok(a), Ok(b)) = (read(exe), read(&path)) {
                        if a == b {
                            let _ = Command::new(path).arg("--skip-update").spawn();
                        }
                    }
                }
            }
            eprintln!("{err}");
            Ok(72)
        }
    }
}
pub fn start(exe: &Path, profile: &Path, dry_run: bool) -> io::Result<bool> {
    let file = profile.join("Pixel.pending");
    if !file.is_file() {
        return Ok(false);
    }
    let bytes = read(&file)?;
    match parse(&bytes) {
        None => return Err(io::ErrorKind::InvalidData.into()),
        Some((v, _)) if v <= current() => {
            let _ = fs::remove_file(file);
            return Ok(false);
        }
        _ => {}
    }
    let worker = sibling(
        exe,
        concat!(".", env!("CARGO_PKG_VERSION"), ".pixel-apply.exe"),
    );
    let own = read(exe)?;
    if worker.is_file() && read(&worker)? == own {
        fs::remove_file(&worker)?;
    }
    let _hold = write_checked(&worker, &own)?;
    Command::new(worker)
        .arg(if dry_run { "--apply-test" } else { "--apply" })
        .spawn()?;
    Ok(true)
}
pub fn profile() -> PathBuf {
    super::PROFILE.get().unwrap().clone()
}
pub extern "system" fn install() -> i32 {
    let result = env::current_exe().and_then(|exe| start(&exe, &profile(), false));
    match result {
        Ok(true) => 1,
        Ok(false) => 0,
        Err(_) => -1,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_short_malformed_and_forged() {
        assert!(parse(MAGIC).is_none());
        let mut fake = vec![0u8; 600];
        fake[..8].copy_from_slice(MAGIC);
        fake[14..16].copy_from_slice(b"MZ");
        assert!(parse(&fake).is_none());
        assert!(parse(&vec![0u8; MAX + 1]).is_none());
    }
}
// Only clean up our own short-lived helper, verified against the retained
// version. Avoid leaving a second launcher on the user's desktop.
pub fn cleanup(exe: &Path, profile: &Path, from: &str) {
    if from.len() > 20
        || from.split('.').count() != 3
        || from.split('.').any(|x| x.parse::<u16>().is_err())
    {
        return;
    }
    let worker = sibling(exe, &format!(".{from}.pixel-apply.exe"));
    let backup = profile.join(format!("Pixel-{from}.previous"));
    if let (Ok(a), Ok(b)) = (read(&worker), read(&backup)) {
        if a == b && a.starts_with(b"MZ") {
            for _ in 0..8 {
                if fs::remove_file(&worker).is_ok() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }
}
