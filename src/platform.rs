//! Small pieces of the operating system: the Recycle Bin, process trees, staying awake,
//! starting with Windows and the system proxy.

use std::path::Path;

/// Deletes a file or folder the person asked to delete: to the Recycle Bin on Windows.
/// Windows asks first if an item can't go there (too big, or a drive without a bin).
/// Nothing at `p` counts as done.
pub fn recycle(p: &Path) -> std::io::Result<()> {
    if !p.exists() {
        return Ok(());
    }
    // Tests (and other systems) delete outright: a test run must not fill the person's bin.
    #[cfg(any(test, not(windows)))]
    {
        if p.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) }
    }
    #[cfg(all(windows, not(test)))]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::Shell::{
            FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FOF_WANTNUKEWARNING, SHFILEOPSTRUCTW,
            SHFileOperationW,
        };
        // The shell needs a full path, ended by two zeros.
        let full = std::path::absolute(p)?;
        let from: Vec<u16> = full.as_os_str().encode_wide().chain([0, 0]).collect();
        let mut op: SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
        op.wFunc = FO_DELETE;
        op.pFrom = from.as_ptr();
        op.fFlags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FOF_WANTNUKEWARNING) as u16;
        let r = unsafe { SHFileOperationW(&mut op) };
        if r != 0 || op.fAnyOperationsAborted != 0 {
            return Err(std::io::Error::other(format!("the Recycle Bin refused ({r:#x})")));
        }
        Ok(())
    }
}

/// Ends a program together with everything it started, when dropped. yt-dlp on Windows is a
/// launcher that runs the real work in a second process (and ffmpeg in a third): stopping only
/// the first left the download running after "Pause".
#[cfg(windows)]
pub struct ProcessTree(windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
unsafe impl Send for ProcessTree {}
#[cfg(windows)]
unsafe impl Sync for ProcessTree {}

#[cfg(windows)]
impl ProcessTree {
    pub fn adopt(process: std::os::windows::io::RawHandle) -> Option<Self> {
        use windows_sys::Win32::System::JobObjects::*;
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job.is_null() {
                return None;
            }
            let tree = ProcessTree(job);
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let ok = SetInformationJobObject(job, JobObjectExtendedLimitInformation, &info as *const _ as _, size_of_val(&info) as u32) != 0
                && AssignProcessToJobObject(job, process as _) != 0;
            ok.then_some(tree)
        }
    }
}

#[cfg(windows)]
impl Drop for ProcessTree {
    fn drop(&mut self) {
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0) };
    }
}

/// Keeps the computer from sleeping while `busy` says so. The request belongs to the thread
/// that made it, so one thread makes and withdraws it.
pub fn keep_awake_while(busy: impl Fn() -> bool + Send + 'static) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Power::{ES_CONTINUOUS, ES_SYSTEM_REQUIRED, SetThreadExecutionState};
        let _ = std::thread::Builder::new().name("fdm-awake".into()).spawn(move || {
            let mut awake = false;
            loop {
                let want = busy();
                if want != awake {
                    awake = want;
                    unsafe { SetThreadExecutionState(ES_CONTINUOUS | if want { ES_SYSTEM_REQUIRED } else { 0 }) };
                }
                std::thread::sleep(std::time::Duration::from_secs(3));
            }
        });
    }
    #[cfg(not(windows))]
    drop(busy);
}

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME: &str = "FastDownloadManager";

/// "Start with Windows": the app starts hidden in the notification area at sign-in.
pub fn set_autostart(on: bool) -> std::io::Result<()> {
    // A test copy with its own data folder must not register itself.
    if std::env::var_os("FDM_DATA_DIR").is_some() {
        return Ok(());
    }
    #[cfg(windows)]
    {
        let (key, _) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).create_subkey(RUN_KEY)?;
        if on {
            let exe = std::env::current_exe()?;
            key.set_value(RUN_NAME, &format!("\"{}\" --background", exe.display()))?;
        } else {
            match key.delete_value(RUN_NAME) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
    }
    let _ = (on, RUN_KEY, RUN_NAME);
    Ok(())
}

/// The proxy set in the environment or in Windows' own settings, as `host:port`.
pub fn system_proxy() -> Option<String> {
    let clean = |s: &str| {
        let s = s.trim();
        let s = s.split_once("://").map_or(s, |x| x.1).trim_end_matches('/');
        (!s.is_empty() && !s.contains('@')).then(|| s.to_string())
    };
    for name in ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"] {
        if let Some(p) = std::env::var(name).ok().as_deref().and_then(clean) {
            return Some(p);
        }
    }
    #[cfg(windows)]
    {
        let key = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Internet Settings")
            .ok()?;
        if key.get_value::<u32, _>("ProxyEnable").unwrap_or(0) == 0 {
            return None;
        }
        let server: String = key.get_value("ProxyServer").ok()?;
        // Either "host:port" or "http=host:port;https=host:port;…"
        if server.contains('=') {
            let find = |k: &str| server.split(';').find_map(|p| p.trim().strip_prefix(k)).and_then(&clean);
            return find("https=").or_else(|| find("http="));
        }
        clean(&server)
    }
    #[cfg(not(windows))]
    None
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::os::windows::process::CommandExt;

    /// Is a process whose command line holds `mark` still running?
    fn running(mark: &str) -> bool {
        let q = format!("@(Get-CimInstance Win32_Process -Filter \"Name='PING.EXE'\" | Where-Object CommandLine -like '*{mark}*').Count");
        let out = std::process::Command::new("powershell").args(["-NoProfile", "-Command", &q]).output().unwrap();
        String::from_utf8_lossy(&out.stdout).trim() != "0"
    }

    #[test]
    fn dropping_the_tree_ends_grandchildren_too() {
        use std::os::windows::io::AsRawHandle;
        // cmd starts ping: the same shape as yt-dlp's launcher and its worker.
        let mark = format!("{}", 10_000 + std::process::id() % 40_000);
        let mut child = std::process::Command::new("cmd")
            .args(["/c", "ping", "-n", "60", "-w", &mark, "127.0.0.1"])
            .creation_flags(0x0800_0000)
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let tree = ProcessTree::adopt(child.as_raw_handle()).expect("job object");
        std::thread::sleep(std::time::Duration::from_millis(1500));
        assert!(running(&mark), "the grandchild started");
        drop(tree);
        std::thread::sleep(std::time::Duration::from_millis(500));
        assert!(!running(&mark), "the grandchild was left running");
        let _ = child.wait();
    }
}

/// What the app's taskbar button shows under its icon.
#[cfg(windows)]
#[derive(Clone, Copy, PartialEq)]
pub enum Progress {
    None,
    /// Working, with no known end.
    Busy,
    /// Thousandths done.
    Part(u16),
}

/// The progress bar Windows draws on a taskbar button. Lives on the interface thread.
#[cfg(windows)]
pub struct TaskbarProgress {
    list: windows::Win32::UI::Shell::ITaskbarList3,
    shown: Option<Progress>,
}

#[cfg(windows)]
impl TaskbarProgress {
    pub fn new() -> Option<Self> {
        use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
        use windows::Win32::UI::Shell::{ITaskbarList3, TaskbarList};
        unsafe {
            let list: ITaskbarList3 = CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER).ok()?;
            list.HrInit().ok()?;
            Some(Self { list, shown: None })
        }
    }

    /// Only talks to Windows when what is shown changes.
    pub fn set(&mut self, hwnd: isize, p: Progress) {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::Shell::{TBPF_INDETERMINATE, TBPF_NOPROGRESS, TBPF_NORMAL};
        if self.shown == Some(p) {
            return;
        }
        let was = self.shown.replace(p);
        let hwnd = HWND(hwnd as _);
        unsafe {
            match p {
                Progress::None => {
                    let _ = self.list.SetProgressState(hwnd, TBPF_NOPROGRESS);
                }
                Progress::Busy => {
                    let _ = self.list.SetProgressState(hwnd, TBPF_INDETERMINATE);
                }
                Progress::Part(n) => {
                    if !matches!(was, Some(Progress::Part(_))) {
                        let _ = self.list.SetProgressState(hwnd, TBPF_NORMAL);
                    }
                    let _ = self.list.SetProgressValue(hwnd, n.min(1000) as u64, 1000);
                }
            }
        }
    }
}
