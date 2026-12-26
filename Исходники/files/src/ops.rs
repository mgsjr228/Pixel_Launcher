//! Shell-owned work runs on a separate STA. The UI never removes a path itself.
use crate::win::{self, wide_os, H};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering::SeqCst},
        Arc,
    },
};
use windows::{
    core::*,
    Win32::{Foundation::HWND, System::Com::*, UI::Shell::*},
};
#[derive(Debug, Clone)]
pub enum Job {
    Open(PathBuf),
    Create(PathBuf, String),
    Rename(PathBuf, String),
    Transfer(Vec<PathBuf>, PathBuf, bool),
    Recycle(Vec<PathBuf>),
}
impl Job {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Open(_) => "Открытие",
            Self::Create(..) => "Создание папки",
            Self::Rename(..) => "Переименование",
            Self::Transfer(_, _, true) => "Перемещение",
            Self::Transfer(..) => "Копирование",
            Self::Recycle(..) => "Перемещение в корзину",
        }
    }
}
pub fn valid_name(s: &str) -> bool {
    let base = s.split('.').next().unwrap_or("").trim_end().to_uppercase();
    !s.is_empty()
        && s.encode_utf16().count() <= 255
        && !s.ends_with([' ', '.'])
        && !s.chars().any(|c| c < ' ' || "<>:\"/\\|?*".contains(c))
        && !matches!(
            base.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        )
        && !((base.starts_with("COM") || base.starts_with("LPT"))
            && base.chars().count() == 4
            && base.ends_with(['1', '2', '3', '4', '5', '6', '7', '8', '9', '¹', '²', '³']))
}
#[derive(Clone, Default)]
pub struct Status {
    pub channel: Arc<std::sync::Mutex<Option<std::process::ChildStdin>>>,
    pub pct: Arc<AtomicU32>,
    pub cancel: Arc<AtomicBool>,
    pub reject: Arc<AtomicBool>,
    pub error: Arc<AtomicI32>,
}
impl Status {
    pub fn stop(&self) {
        self.cancel.store(true, SeqCst);
        if let Some(mut pipe) = self.channel.lock().unwrap().take() {
            use std::io::Write;
            let _ = pipe.write_all(&[1]);
        }
    }
    pub fn cancelled(&self) -> bool {
        self.cancel.load(SeqCst)
    }
}
fn abort() -> Error {
    Error::from_hresult(HRESULT(0x800704c7u32 as i32))
}
#[implement(IFileOperationProgressSink)]
struct Progress {
    state: Status,
}
impl Progress {
    fn check(&self) -> Result<()> {
        if self.state.cancelled() {
            Err(abort())
        } else {
            Ok(())
        }
    }
    fn result(&self, hr: HRESULT) -> Result<()> {
        if hr.is_err() {
            self.state.error.store(hr.0, SeqCst);
        }
        self.check()
    }
}
#[allow(unused_variables)]
impl IFileOperationProgressSink_Impl for Progress_Impl {
    fn StartOperations(&self) -> Result<()> {
        self.check()
    }
    fn FinishOperations(&self, hrresult: HRESULT) -> Result<()> {
        self.result(hrresult)
    }
    fn PreRenameItem(
        &self,
        dwflags: u32,
        _psiitem: Option<&IShellItem>,
        _psznewname: &PCWSTR,
    ) -> Result<()> {
        self.check()
    }
    fn PostRenameItem(
        &self,
        dwflags: u32,
        _psiitem: Option<&IShellItem>,
        _psznewname: &PCWSTR,
        hrrename: HRESULT,
        _psinewlycreated: Option<&IShellItem>,
    ) -> Result<()> {
        self.result(hrrename)
    }
    fn PreMoveItem(
        &self,
        dwflags: u32,
        _psiitem: Option<&IShellItem>,
        _psidestinationfolder: Option<&IShellItem>,
        _psznewname: &PCWSTR,
    ) -> Result<()> {
        self.check()
    }
    fn PostMoveItem(
        &self,
        dwflags: u32,
        _psiitem: Option<&IShellItem>,
        _psidestinationfolder: Option<&IShellItem>,
        _psznewname: &PCWSTR,
        hrmove: HRESULT,
        _psinewlycreated: Option<&IShellItem>,
    ) -> Result<()> {
        self.result(hrmove)
    }
    fn PreCopyItem(
        &self,
        dwflags: u32,
        _psiitem: Option<&IShellItem>,
        _psidestinationfolder: Option<&IShellItem>,
        _psznewname: &PCWSTR,
    ) -> Result<()> {
        self.check()
    }
    fn PostCopyItem(
        &self,
        dwflags: u32,
        _psiitem: Option<&IShellItem>,
        _psidestinationfolder: Option<&IShellItem>,
        _psznewname: &PCWSTR,
        hrcopy: HRESULT,
        _psinewlycreated: Option<&IShellItem>,
    ) -> Result<()> {
        self.result(hrcopy)
    }
    fn PreDeleteItem(&self, dwflags: u32, _psiitem: Option<&IShellItem>) -> Result<()> {
        if dwflags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 == 0 {
            self.state.reject.store(true, SeqCst);
            return Err(abort());
        }
        self.check()
    }
    fn PostDeleteItem(
        &self,
        dwflags: u32,
        _psiitem: Option<&IShellItem>,
        hrdelete: HRESULT,
        _psinewlycreated: Option<&IShellItem>,
    ) -> Result<()> {
        self.result(hrdelete)
    }
    fn PreNewItem(
        &self,
        dwflags: u32,
        _psidestinationfolder: Option<&IShellItem>,
        _psznewname: &PCWSTR,
    ) -> Result<()> {
        self.check()
    }
    fn PostNewItem(
        &self,
        dwflags: u32,
        _psidestinationfolder: Option<&IShellItem>,
        _psznewname: &PCWSTR,
        _psztemplatename: &PCWSTR,
        _dwfileattributes: u32,
        hrnew: HRESULT,
        _psinewitem: Option<&IShellItem>,
    ) -> Result<()> {
        self.result(hrnew)
    }
    fn UpdateProgress(&self, iworktotal: u32, iworksofar: u32) -> Result<()> {
        if iworktotal > 0 {
            let p = ((iworksofar as u64 * 100 / iworktotal as u64).min(100)) as u32;
            if self.state.pct.swap(p, SeqCst) != p {
                crate::bridge::progress(p);
            }
        }
        self.check()
    }
    fn ResetTimer(&self) -> Result<()> {
        self.check()
    }
    fn PauseTimer(&self) -> Result<()> {
        self.check()
    }
    fn ResumeTimer(&self) -> Result<()> {
        self.check()
    }
}
unsafe fn item(path: &Path) -> Result<IShellItem> {
    if !path.is_absolute() {
        return Err(Error::from_hresult(HRESULT(0x80070057u32 as i32)));
    }
    let w = wide_os(path.as_os_str());
    SHCreateItemFromParsingName(PCWSTR(w.as_ptr()), None)
}
unsafe fn execute(h: H, job: &Job, state: &Status) -> Result<()> {
    let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)?;
    op.SetOwnerWindow(HWND(h as _))?;
    let mut flags = FOF_ALLOWUNDO
        | FOFX_ADDUNDORECORD
        | FOFX_SHOWELEVATIONPROMPT
        | FOF_WANTNUKEWARNING
        | FOF_SILENT;
    if matches!(job, Job::Recycle(_)) {
        flags |= FOFX_RECYCLEONDELETE;
    }
    if let Job::Transfer(items, dest, false) = job {
        if items.iter().all(|p| p.parent() == Some(dest.as_path())) {
            flags |= FOF_RENAMEONCOLLISION;
        }
    }
    op.SetOperationFlags(flags)?;
    let sink: IFileOperationProgressSink = Progress {
        state: state.clone(),
    }
    .into();
    let cookie = op.Advise(&sink)?;
    let result = (|| {
        match job {
            Job::Open(_) => unreachable!(),
            Job::Create(folder, name) => op.NewItem(
                &item(folder)?,
                16,
                PCWSTR(crate::wide(name).as_ptr()),
                PCWSTR::null(),
                None,
            )?,
            Job::Rename(file, name) => {
                op.RenameItem(&item(file)?, PCWSTR(crate::wide(name).as_ptr()), None)?
            }
            Job::Transfer(files, dest, cut) => {
                let folder = item(dest)?;
                for p in files {
                    if state.cancelled() {
                        return Err(abort());
                    }
                    if *cut && p.parent() == Some(dest.as_path()) {
                        continue;
                    }
                    if dest.starts_with(p) {
                        return Err(Error::from_hresult(HRESULT(0x80070057u32 as i32)));
                    }
                    let source = item(p)?;
                    if *cut {
                        op.MoveItem(&source, &folder, PCWSTR::null(), None)?;
                    } else {
                        op.CopyItem(&source, &folder, PCWSTR::null(), None)?;
                    }
                }
            }
            Job::Recycle(files) => {
                for p in files {
                    if state.cancelled() {
                        return Err(abort());
                    }
                    if p.file_name().is_none() || p.parent().is_none() {
                        return Err(abort());
                    }
                    op.DeleteItem(&item(p)?, None)?;
                }
            }
        }
        if state.cancelled() {
            return Err(abort());
        }
        op.PerformOperations()?;
        if op.GetAnyOperationsAborted()?.as_bool() {
            return Err(abort());
        }
        HRESULT(state.error.load(SeqCst)).ok()
    })();
    let _ = op.Unadvise(cookie);
    result
}
pub fn perform(h: H, job: &Job, state: &Status) -> std::result::Result<(), String> {
    if let Job::Create(_, s) | Job::Rename(_, s) = job {
        if !valid_name(s) {
            return Err("Недопустимое имя".into());
        }
    }
    let result = unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|e| e.message())?;
        let r = if let Job::Open(p) = job {
            if p.is_absolute() && win::shell(h, p) {
                Ok(())
            } else {
                Err(Error::from_win32())
            }
        } else {
            execute(h, job, state)
        };
        CoUninitialize();
        r
    };
    if state.reject.load(SeqCst) {
        return Err("Корзина недоступна. Удаление отменено.".into());
    }
    result.map_err(|e| {
        if state.cancelled() || e.code() == abort().code() {
            "Операция отменена".into()
        } else {
            format!("{} ({:08X})", e.message(), e.code().0)
        }
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names() {
        for s in [
            "", ".", "..", "a/1", "a:b", "CON", "nul.exe", "LPT1.txt", "test. ", "bad?",
        ] {
            assert!(!valid_name(s), "{s}");
        }
        for s in ["Документы", "COM11", "📷 2026", ".config"] {
            assert!(valid_name(s));
        }
    }
}
pub fn shell_dialog(h: H, path: PathBuf, open_with: bool) -> bool {
    if !path.is_absolute() {
        return false;
    }
    let path = wide_os(path.as_os_str());
    unsafe {
        if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
            return false;
        }
        let owner = HWND(h as _);
        let result = if open_with {
            let info = OPENASINFO {
                pcszFile: PCWSTR(path.as_ptr()),
                pcszClass: PCWSTR::null(),
                oaifInFlags: OAIF_EXEC | OAIF_HIDE_REGISTRATION,
            };
            match SHOpenWithDialog(owner, &info) {
                Ok(()) => true,
                Err(e) => e.code().0 == 0x800704c7u32 as i32,
            }
        } else {
            SHObjectProperties(owner, SHOP_FILEPATH, PCWSTR(path.as_ptr()), PCWSTR::null())
                .as_bool()
        };
        CoUninitialize();
        result
    }
}
