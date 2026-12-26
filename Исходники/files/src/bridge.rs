//! Short-lived Shell worker. The main process never loads third-party copy hooks.
//! Only anonymous inherited pipes are used. No paths are passed through the command line.
use crate::{
    ops::{self, Job, Status},
    win::{self, H},
};
use std::{
    ffi::OsString,
    io::{self, Read, Write},
    os::windows::{ffi::OsStringExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::Ordering::Relaxed,
};
#[link(name = "kernel32")]
extern "system" {
    fn GetStdHandle(id: u32) -> H;
    fn GetNamedPipeServerProcessId(h: H, pid: &mut u32) -> i32;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> H;
    fn CloseHandle(h: H) -> i32;
    fn QueryFullProcessImageNameW(h: H, flags: u32, name: *mut u16, n: &mut u32) -> i32;
}
#[link(name = "user32")]
extern "system" {
    fn GetWindowThreadProcessId(h: H, pid: &mut u32) -> u32;
}
pub static PEAK: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
fn parent_matches(owner: H) -> bool {
    unsafe {
        let mut pid = 0;
        let mut other = 0;
        if owner == 0
            || GetWindowThreadProcessId(owner, &mut pid) == 0
            || pid == 0
            || GetNamedPipeServerProcessId(GetStdHandle(-10i32 as u32), &mut other) == 0
            || other != pid
        {
            return false;
        }
        let p = OpenProcess(0x1000, 0, pid);
        if p == 0 {
            return false;
        }
        let mut buf = vec![0; 32768];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(p, 0, buf.as_mut_ptr(), &mut n) != 0;
        CloseHandle(p);
        ok && std::env::current_exe()
            .is_ok_and(|s| s == Path::new(&OsString::from_wide(&buf[..n as usize])))
    }
}
fn put_path(out: &mut impl Write, p: &Path) -> io::Result<()> {
    let units = win::wide_os(p.as_os_str());
    out.write_all(&((units.len() - 1) as u32).to_le_bytes())?;
    for u in &units[..units.len() - 1] {
        out.write_all(&u.to_le_bytes())?;
    }
    Ok(())
}
fn take_u32(input: &mut impl Read) -> io::Result<u32> {
    let mut b = [0; 4];
    input.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b))
}
fn take_path(input: &mut impl Read) -> io::Result<PathBuf> {
    let n = take_u32(input)? as usize;
    if !(1..=32767).contains(&n) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut b = vec![0; n * 2];
    input.read_exact(&mut b)?;
    let s: Vec<_> = b
        .chunks_exact(2)
        .map(|p| u16::from_le_bytes([p[0], p[1]]))
        .collect();
    if s.contains(&0) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(PathBuf::from(OsString::from_wide(&s)))
}
fn write_job(out: &mut impl Write, job: &Job) -> io::Result<()> {
    let (tag, items): (u32, &[PathBuf]) = match job {
        Job::Create(p, n) | Job::Rename(p, n) => {
            out.write_all(
                &(if matches!(job, Job::Create(..)) {
                    1u32
                } else {
                    2
                })
                .to_le_bytes(),
            )?;
            put_path(out, p)?;
            return put_path(out, Path::new(n));
        }
        Job::Open(p) => {
            out.write_all(&6u32.to_le_bytes())?;
            return put_path(out, p);
        }
        Job::Transfer(items, d, cut) => {
            out.write_all(&(if *cut { 4u32 } else { 3 }).to_le_bytes())?;
            put_path(out, d)?;
            (0, items)
        }
        Job::Recycle(items) => (5, items),
    };
    if tag != 0 {
        out.write_all(&tag.to_le_bytes())?;
    }
    out.write_all(&(items.len() as u32).to_le_bytes())?;
    for p in items {
        put_path(out, p)?;
    }
    Ok(())
}
fn read_job(input: &mut impl Read) -> io::Result<Job> {
    let tag = take_u32(input)?;
    if tag == 6 {
        return Ok(Job::Open(take_path(input)?));
    }
    if tag == 1 || tag == 2 {
        let file = take_path(input)?;
        let name = take_path(input)?
            .into_os_string()
            .into_string()
            .map_err(|_| io::ErrorKind::InvalidData)?;
        if !ops::valid_name(&name) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        return Ok(if tag == 1 {
            Job::Create(file, name)
        } else {
            Job::Rename(file, name)
        });
    }
    if !(3..=5).contains(&tag) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let dest = if tag == 5 {
        None
    } else {
        Some(take_path(input)?)
    };
    let n = take_u32(input)?;
    if n == 0 || n > 100000 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let files = (0..n)
        .map(|_| take_path(input))
        .collect::<io::Result<_>>()?;
    Ok(if let Some(d) = dest {
        Job::Transfer(files, d, tag == 4)
    } else {
        Job::Recycle(files)
    })
}
pub fn worker() -> io::Result<()> {
    let mut input = io::stdin().lock();
    let mut bytes = [0; 8];
    input.read_exact(&mut bytes)?;
    let owner = H::from_le_bytes(bytes);
    if !parent_matches(owner) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let job = read_job(&mut input)?;
    drop(input);
    let state = Status::default();
    let signal = state.clone();
    std::thread::spawn(move || {
        let mut b = [0; 1];
        let _ = io::stdin().read_exact(&mut b);
        signal.stop();
    });
    let result = ops::perform(owner, &job, &state);
    let mut out = io::stdout().lock();
    out.write_all(&[253])?;
    out.write_all(&crate::bench::peak_ws().to_le_bytes())?;
    match result {
        Ok(()) => out.write_all(&[254])?,
        Err(msg) => {
            out.write_all(&[255])?;
            out.write_all(msg.as_bytes())?;
        }
    }
    out.flush()
}
pub fn progress(p: u32) {
    let mut stream = io::stdout().lock();
    let _ = stream.write_all(&[p.min(100) as u8]);
    let _ = stream.flush();
}
fn relay(h: H, job: &Job, state: &Status) -> io::Result<Result<(), String>> {
    let mut p = Command::new(std::env::current_exe()?)
        .arg("--shell-worker")
        .creation_flags(0x08000000)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut out = io::BufWriter::new(p.stdin.take().unwrap());
    out.write_all(&h.to_le_bytes())?;
    write_job(&mut out, job)?;
    out.flush()?;
    let mut output = p.stdout.take().unwrap();
    *state.channel.lock().unwrap() = Some(out.into_inner().map_err(|v| v.into_error())?);
    if state.cancelled() {
        state.stop();
    }
    let result = loop {
        let mut b = [0; 1];
        if output.read_exact(&mut b).is_err() {
            break Err("Связь с обработчиком Windows прервана".into());
        }
        match b[0] {
            0..=100 => {
                state.pct.store(b[0] as u32, Relaxed);
                win::post(h, win::WAKE);
            }
            253 => {
                let mut bytes = [0; 8];
                output.read_exact(&mut bytes)?;
                PEAK.fetch_max(usize::from_le_bytes(bytes), Relaxed);
            }
            254 => break Ok(()),
            255 => {
                let mut msg = String::new();
                output.take(8192).read_to_string(&mut msg)?;
                break Err(msg);
            }
            _ => break Err("Ошибка связи".into()),
        }
    };
    state.channel.lock().unwrap().take();
    let _ = p.wait();
    Ok(result)
}
pub fn dispatch(h: H, job: &Job, state: &Status) -> Result<(), String> {
    if state.cancelled() {
        return Err("Операция отменена".into());
    }
    relay(h, job, state).unwrap_or_else(|e| Err(e.to_string()))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        let src = PathBuf::from(r"C:\Каталог\🦀.txt");
        let dest = PathBuf::from(r"C:\test");
        let mut data = vec![];
        write_job(
            &mut data,
            &Job::Transfer(vec![src.clone()], dest.clone(), true),
        )
        .unwrap();
        assert!(
            matches!(read_job(&mut &data[..]),Ok(Job::Transfer(v,d,true))if d==dest&&v[0]==src)
        );
        assert!(read_job(&mut &data[..3]).is_err());
    }
}
