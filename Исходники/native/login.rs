//! Single current-user Startup shortcut. Never take over another file that
//! happens to use the same name. The portable build does not opt in on launch.
use std::{
    fs, io,
    os::windows::ffi::OsStrExt,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};
use windows::{
    core::{w, Interface, PCWSTR},
    Win32::{System::Com::*, UI::Shell::*},
};
const NAME: &str = "Pixel Launcher.lnk";
const ID: &str = "Pixel Launcher / Windows sign-in v1";
fn wide_path(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain([0]).collect()
}
fn read(buf: &[u16]) -> String {
    String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0).unwrap_or(buf.len())])
}
fn ioerr(e: windows::core::Error) -> io::Error {
    io::Error::other(e.to_string())
}
fn create() -> io::Result<IShellLinkW> {
    unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(ioerr) }
}
pub struct Startup {
    link: PathBuf,
    exe: PathBuf,
}
impl Startup {
    pub fn current() -> io::Result<Self> {
        Self::for_exe(std::env::current_exe()?)
    }
    pub fn for_exe(exe: PathBuf) -> io::Result<Self> {
        let dir = unsafe {
            let p =
                SHGetKnownFolderPath(&FOLDERID_Startup, KF_FLAG_DEFAULT, None).map_err(ioerr)?;
            let folder = p.to_string().map(PathBuf::from);
            CoTaskMemFree(Some(p.0.cast()));
            folder.map_err(io::Error::other)?
        };
        Ok(Self::in_dir(dir, exe))
    }
    pub fn in_dir(dir: PathBuf, exe: PathBuf) -> Self {
        Self {
            link: dir.join(NAME),
            exe,
        }
    }
    pub fn enabled(&self) -> bool {
        self.owned(&self.link)
    }
    fn owned(&self, path: &Path) -> bool {
        if !fs::symlink_metadata(path)
            .is_ok_and(|m| m.is_file() && m.file_attributes() & 0x400 == 0 && m.len() < 1024 * 1024)
        {
            return false;
        }
        let Ok(link) = create() else {
            return false;
        };
        let Ok(file) = link.cast::<IPersistFile>() else {
            return false;
        };
        unsafe {
            let mut p = vec![0u16; 32768];
            let mut args = [0u16; 256];
            let mut desc = [0u16; 256];
            file.Load(PCWSTR(wide_path(path).as_ptr()), STGM_READ)
                .is_ok()
                && link
                    .GetPath(&mut p, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)
                    .is_ok()
                && link.GetArguments(&mut args).is_ok()
                && link.GetDescription(&mut desc).is_ok()
                && read(&desc) == ID
                && read(&args) == "--login"
                && read(&p).eq_ignore_ascii_case(&self.exe.to_string_lossy())
        }
    }
    pub fn set(&self, on: bool) -> io::Result<()> {
        if self.enabled() {
            if !on {
                fs::remove_file(&self.link)?;
            }
            return Ok(());
        }
        if !on {
            return Ok(());
        }
        if self.link.try_exists()? {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        if !self.exe.is_absolute() || !self.exe.is_file() {
            return Err(io::ErrorKind::NotFound.into());
        }
        let temp = self
            .link
            .with_file_name(format!("Pixel-{}.tmp", std::process::id()));
        if temp.try_exists()? {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        let save = || -> io::Result<()> {
            let link = create()?;
            unsafe {
                link.SetPath(PCWSTR(wide_path(&self.exe).as_ptr()))
                    .map_err(ioerr)?;
                link.SetArguments(w!("--login")).map_err(ioerr)?;
                link.SetDescription(PCWSTR(crate::wide(ID).as_ptr()))
                    .map_err(ioerr)?;
                link.SetWorkingDirectory(PCWSTR(wide_path(self.exe.parent().unwrap()).as_ptr()))
                    .map_err(ioerr)?;
                link.SetIconLocation(PCWSTR(wide_path(&self.exe).as_ptr()), 0)
                    .map_err(ioerr)?;
                link.cast::<IPersistFile>()
                    .map_err(ioerr)?
                    .Save(PCWSTR(wide_path(&temp).as_ptr()), true)
                    .map_err(ioerr)?;
            }
            drop(link);
            if !self.owned(&temp) {
                return Err(io::ErrorKind::InvalidData.into());
            }
            unsafe {
                windows::Win32::Storage::FileSystem::MoveFileW(
                    PCWSTR(wide_path(&temp).as_ptr()),
                    PCWSTR(wide_path(&self.link).as_ptr()),
                )
                .map_err(ioerr)
            }
        };
        let result = save();
        if result.is_err() {
            let _ = fs::remove_file(temp);
        }
        result
    }
}
