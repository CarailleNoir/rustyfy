use std::ffi::OsStr;
use std::fs;
use std::iter;
use std::mem;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr;
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, GENERIC_ALL, GetLastError, HANDLE, HWND, LPARAM, TRUE,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_BASIC_PROCESS_ID_LIST, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectBasicProcessIdList, JobObjectExtendedLimitInformation, QueryInformationJobObject,
    SetInformationJobObject,
};
use windows_sys::Win32::System::ProcessStatus::{
    K32EmptyWorkingSet, K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX2,
};
use windows_sys::Win32::System::StationsAndDesktops::{
    CloseDesktop, CreateDesktopW, EnumDesktopWindows, HDESK, SetThreadDesktop,
};
use windows_sys::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_SUSPENDED, CreateMutexW, CreateProcessW, GetCurrentProcess,
    MEMORY_PRIORITY_INFORMATION, MEMORY_PRIORITY_VERY_LOW, OpenProcess, PROCESS_INFORMATION,
    PROCESS_QUERY_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
    PROCESS_SET_QUOTA, PROCESS_TERMINATE, ProcessMemoryPriority, ResumeThread, STARTUPINFOW,
    SetProcessInformation, TerminateProcess,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, SW_RESTORE,
    SetForegroundWindow, ShowWindow, WM_CLOSE,
};

use super::cache::Cache;
use super::claims::Claims;
use super::{Appearance, HostError, signature};

pub const DOWNLOAD: &str = "https://download.scdn.co/SpotifyFullSetupX64.exe";
pub const PACKAGE: &str = "engine.exe";
pub const CLIENT: &str = "spotify_cli.exe";
pub const RESOURCES: &str = "Apps/xpui.spa";
pub const AVAILABLE: bool = true;

const EXECUTABLE: &str = "Spotify.exe";
const PREFERENCES: &str = "Spotify/prefs";
const CACHE: &str = "Spotify";
const LOGIN_KEYS: &str = "autologin.";
const DESKTOP: &str = "Rustyfy";
const MUTEX: &str = "Local\\RustyfyInstance";
const LIGHT_ARGUMENTS: &str = "--disable-gpu --disable-gpu-compositing --renderer-process-limit=1 \
     --process-per-site --disk-cache-size=52428800";
const HIDDEN_ARGUMENTS: &str = "--minimized --blink-settings=scriptEnabled=false";
const CLOSE_TIMEOUT: Duration = Duration::from_secs(8);
const CLOSE_POLL: Duration = Duration::from_millis(100);
const MAX_JOB_PROCESSES: usize = 64;

struct Desktop(HDESK);

unsafe impl Send for Desktop {}
unsafe impl Sync for Desktop {}

impl Desktop {
    fn create() -> Result<Self, HostError> {
        let name = wide(DESKTOP);
        let handle = unsafe {
            CreateDesktopW(
                name.as_ptr(),
                ptr::null(),
                ptr::null(),
                0,
                GENERIC_ALL,
                ptr::null(),
            )
        };
        if handle.is_null() {
            return Err(HostError::last("bureau invisible"));
        }
        Ok(Self(handle))
    }

    fn close_windows(&self, processes: &[u32]) {
        thread::scope(|scope| {
            scope.spawn(|| {
                if unsafe { SetThreadDesktop(self.0) } != 0 {
                    request_close(self.0, processes);
                }
            });
        });
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        unsafe { CloseDesktop(self.0) };
    }
}

pub struct Engine {
    executable: PathBuf,
    job: OwnedHandle,
    desktop: Desktop,
    claims: Claims,
    cache: Cache,
}

impl Engine {
    pub fn launch(directory: &Path, cache_limit: u32) -> Result<Self, HostError> {
        let executable = directory.join(EXECUTABLE);
        if !executable.is_file() {
            return Err(HostError::MissingEngine);
        }
        close_running_spotify();
        let engine = Self {
            claims: Claims::record(&executable),
            executable,
            job: create_job()?,
            desktop: Desktop::create()?,
            cache: Cache::new(cache_limit),
        };
        engine.relaunch(Appearance::Hidden)?;
        Ok(engine)
    }

    pub fn is_running(&self) -> bool {
        !self.processes().is_empty()
    }

    pub fn memory(&self) -> usize {
        memory_of(&self.processes()) + private_memory(unsafe { GetCurrentProcess() })
    }

    pub fn release_unused_memory(&self) {
        let access = PROCESS_QUERY_INFORMATION | PROCESS_SET_INFORMATION | PROCESS_SET_QUOTA;
        for process in self
            .processes()
            .into_iter()
            .filter_map(|id| open_process(id, access))
        {
            release(process.as_raw_handle());
        }
    }

    pub fn cache(&self) -> &Cache {
        &self.cache
    }

    pub fn give_back_claims(&self) {
        self.claims.restore();
    }

    pub fn shut_down(&self) {
        let processes = self.processes();
        self.desktop.close_windows(&processes);
        request_close(ptr::null_mut(), &processes);
        let deadline = Instant::now() + CLOSE_TIMEOUT;
        while self.is_running() && Instant::now() < deadline {
            thread::sleep(CLOSE_POLL);
        }
        self.give_back_claims();
    }

    pub fn relaunch(&self, appearance: Appearance) -> Result<(), HostError> {
        self.cache.tidy();
        let application = wide(&self.executable);
        let (arguments, desktop) = match appearance {
            Appearance::Hidden => (HIDDEN_ARGUMENTS, DESKTOP),
            Appearance::Visible => ("", "Default"),
        };
        let mut command_line = wide(format!(
            "\"{}\" {LIGHT_ARGUMENTS} {arguments}",
            self.executable.display()
        ));
        let current_directory = wide(self.executable.parent().unwrap_or(Path::new("")));
        let mut desktop = wide(format!("WinSta0\\{desktop}"));
        let startup = STARTUPINFOW {
            cb: size_of_u32::<STARTUPINFOW>(),
            lpDesktop: desktop.as_mut_ptr(),
            ..Default::default()
        };
        let mut created = PROCESS_INFORMATION::default();
        let success = unsafe {
            CreateProcessW(
                application.as_ptr(),
                command_line.as_mut_ptr(),
                ptr::null(),
                ptr::null(),
                0,
                CREATE_SUSPENDED,
                ptr::null(),
                current_directory.as_ptr(),
                &raw const startup,
                &raw mut created,
            )
        };
        if success == 0 {
            return Err(HostError::last("lancement de Spotify"));
        }
        let process = unsafe { OwnedHandle::from_raw_handle(created.hProcess) };
        let main_thread = unsafe { OwnedHandle::from_raw_handle(created.hThread) };
        if unsafe { AssignProcessToJobObject(self.job.as_raw_handle(), process.as_raw_handle()) }
            == 0
        {
            let error = HostError::last("rattachement de Spotify");
            unsafe { TerminateProcess(process.as_raw_handle(), 1) };
            return Err(error);
        }
        unsafe { ResumeThread(main_thread.as_raw_handle()) };
        Ok(())
    }

    pub fn processes(&self) -> Vec<u32> {
        #[repr(C)]
        struct ProcessList {
            header: JOBOBJECT_BASIC_PROCESS_ID_LIST,
            overflow: [usize; MAX_JOB_PROCESSES],
        }
        let mut list: ProcessList = unsafe { mem::zeroed() };
        let success = unsafe {
            QueryInformationJobObject(
                self.job.as_raw_handle(),
                JobObjectBasicProcessIdList,
                (&raw mut list).cast(),
                size_of_u32::<ProcessList>(),
                ptr::null_mut(),
            )
        };
        if success == 0 {
            return Vec::new();
        }
        let count = usize::try_from(list.header.NumberOfProcessIdsInList).unwrap_or_default();
        list.header
            .ProcessIdList
            .iter()
            .chain(&list.overflow)
            .take(count)
            .filter_map(|&id| u32::try_from(id).ok())
            .collect()
    }
}

pub struct Instance {
    _mutex: OwnedHandle,
}

impl Instance {
    pub fn acquire(window_title: &str, patience: Duration) -> Result<Option<Self>, HostError> {
        let deadline = Instant::now() + patience;
        loop {
            if let Some(instance) = Self::claim()? {
                return Ok(Some(instance));
            }
            if Instant::now() >= deadline {
                show_window(window_title);
                return Ok(None);
            }
            thread::sleep(CLOSE_POLL);
        }
    }

    fn claim() -> Result<Option<Self>, HostError> {
        let name = wide(MUTEX);
        let handle = unsafe { CreateMutexW(ptr::null(), TRUE, name.as_ptr()) };
        let already_open = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        if handle.is_null() {
            return Err(HostError::last("verrou d’instance"));
        }
        let mutex = unsafe { OwnedHandle::from_raw_handle(handle) };
        Ok((!already_open).then_some(Self { _mutex: mutex }))
    }
}

pub fn data_directory() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
}

pub fn cache_directory() -> Option<PathBuf> {
    data_directory().map(|local| local.join(CACHE))
}

pub fn preferences() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|roaming| PathBuf::from(roaming).join(PREFERENCES))
}

pub fn unpack(package: &Path, destination: &Path) -> Result<(), HostError> {
    signature::verify(package)?;
    let status = Command::new(package)
        .arg("/extract")
        .arg(destination)
        .status()
        .map_err(|error| HostError::System("préparation du moteur", error))?;
    if status.success() && destination.join(EXECUTABLE).is_file() {
        Ok(())
    } else {
        Err(HostError::MissingEngine)
    }
}

pub fn forget_login() -> Result<(), HostError> {
    let Some(preferences) = preferences() else {
        return Ok(());
    };
    let failure = |error| HostError::System("déconnexion", error);
    let text = fs::read_to_string(&preferences).map_err(failure)?;
    fs::write(&preferences, without_login(&text)).map_err(failure)
}

fn without_login(preferences: &str) -> String {
    preferences
        .split_inclusive('\n')
        .filter(|line| !line.starts_with(LOGIN_KEYS))
        .collect()
}

pub fn memory_of(processes: &[u32]) -> usize {
    processes
        .iter()
        .filter_map(|&id| open_process(id, PROCESS_QUERY_LIMITED_INFORMATION))
        .map(|process| private_memory(process.as_raw_handle()))
        .sum()
}

pub fn hide_console(command: &mut Command) {
    command.creation_flags(CREATE_NO_WINDOW);
}

fn create_job() -> Result<OwnedHandle, HostError> {
    let handle = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
    if handle.is_null() {
        return Err(HostError::last("groupe de processus"));
    }
    let job = unsafe { OwnedHandle::from_raw_handle(handle) };
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    let success = unsafe {
        SetInformationJobObject(
            job.as_raw_handle(),
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of_u32::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>(),
        )
    };
    if success == 0 {
        return Err(HostError::last("réglage du groupe de processus"));
    }
    Ok(job)
}

fn close_running_spotify() {
    let running = spotify_processes();
    if running.is_empty() {
        return;
    }
    request_close(ptr::null_mut(), &running);
    let deadline = Instant::now() + CLOSE_TIMEOUT;
    while !spotify_processes().is_empty() && Instant::now() < deadline {
        thread::sleep(CLOSE_POLL);
    }
    for process in spotify_processes()
        .into_iter()
        .filter_map(|id| open_process(id, PROCESS_TERMINATE))
    {
        unsafe { TerminateProcess(process.as_raw_handle(), 0) };
    }
}

fn spotify_processes() -> Vec<u32> {
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot.is_null() || snapshot.addr() == usize::MAX {
        return Vec::new();
    }
    let snapshot = unsafe { OwnedHandle::from_raw_handle(snapshot) };
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of_u32::<PROCESSENTRY32W>(),
        ..Default::default()
    };
    let expected: Vec<u16> = OsStr::new(EXECUTABLE).encode_wide().collect();
    let mut found = Vec::new();
    let mut available = unsafe { Process32FirstW(snapshot.as_raw_handle(), &raw mut entry) };
    while available != 0 {
        let name = entry.szExeFile.split(|&unit| unit == 0).next();
        if name == Some(expected.as_slice()) {
            found.push(entry.th32ProcessID);
        }
        available = unsafe { Process32NextW(snapshot.as_raw_handle(), &raw mut entry) };
    }
    found
}

fn request_close(desktop: HDESK, processes: &[u32]) {
    unsafe extern "system" fn visit(window: HWND, parameter: LPARAM) -> i32 {
        let processes = unsafe { &*(parameter as *const &[u32]) };
        let mut owner = 0;
        unsafe { GetWindowThreadProcessId(window, &raw mut owner) };
        if processes.contains(&owner) && unsafe { IsWindowVisible(window) } != 0 {
            unsafe { PostMessageW(window, WM_CLOSE, 0, 0) };
        }
        TRUE
    }
    let parameter = &raw const processes as LPARAM;
    unsafe { EnumDesktopWindows(desktop, Some(visit), parameter) };
}

fn show_window(title: &str) {
    let title = wide(title);
    let window = unsafe { FindWindowW(ptr::null(), title.as_ptr()) };
    if !window.is_null() {
        unsafe {
            ShowWindow(window, SW_RESTORE);
            SetForegroundWindow(window);
        }
    }
}

fn open_process(id: u32, access: u32) -> Option<OwnedHandle> {
    let handle = unsafe { OpenProcess(access, 0, id) };
    (!handle.is_null()).then(|| unsafe { OwnedHandle::from_raw_handle(handle) })
}

fn private_memory(process: HANDLE) -> usize {
    let mut counters = PROCESS_MEMORY_COUNTERS_EX2 {
        cb: size_of_u32::<PROCESS_MEMORY_COUNTERS_EX2>(),
        ..Default::default()
    };
    let size = counters.cb;
    let success = unsafe { K32GetProcessMemoryInfo(process, (&raw mut counters).cast(), size) };
    if success == 0 {
        0
    } else {
        counters.PrivateWorkingSetSize
    }
}

fn release(process: HANDLE) {
    let priority = MEMORY_PRIORITY_INFORMATION {
        MemoryPriority: MEMORY_PRIORITY_VERY_LOW,
    };
    unsafe {
        SetProcessInformation(
            process,
            ProcessMemoryPriority,
            (&raw const priority).cast(),
            size_of_u32::<MEMORY_PRIORITY_INFORMATION>(),
        );
        K32EmptyWorkingSet(process);
    }
}

fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain(iter::once(0)).collect()
}

const fn size_of_u32<T>() -> u32 {
    #[allow(clippy::cast_possible_truncation)]
    let size = size_of::<T>() as u32;
    size
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signing_out_only_forgets_the_login() {
        let kept = without_login("a.b=1\nautologin.blob=\"x\"\nautologin.username=\"y\"\nc=2\n");
        assert_eq!(kept, "a.b=1\nc=2\n");
    }
}
