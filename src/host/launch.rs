use std::ffi::{OsStr, c_void};
use std::iter;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr;

use windows_sys::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::System::JobObjects::AssignProcessToJobObject;
use windows_sys::Win32::System::Threading::{
    CREATE_SUSPENDED, CreateProcessW, DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT,
    GetExitCodeProcess, INFINITE, InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST,
    PROC_THREAD_ATTRIBUTE_PARENT_PROCESS, PROCESS_INFORMATION, ResumeThread, STARTUPINFOEXW,
    STARTUPINFOW, TerminateProcess, UpdateProcThreadAttribute, WaitForSingleObject,
};

use super::HostError;

pub struct Launch<'a> {
    pub program: &'a Path,
    pub arguments: &'a str,
    pub desktop: &'a str,
    pub parent: Option<&'a OwnedHandle>,
}

pub struct Launched {
    process: OwnedHandle,
    main_thread: OwnedHandle,
}

impl Launch<'_> {
    pub fn suspended(&self) -> Result<Launched, HostError> {
        let parent = self.parent.map(AsRawHandle::as_raw_handle);
        let mut lineage = parent.as_ref().map(Lineage::from).transpose()?;
        let application = wide(self.program);
        let mut command_line = wide(format!("\"{}\" {}", self.program.display(), self.arguments));
        let directory = wide(self.program.parent().unwrap_or(Path::new("")));
        let mut desktop = wide(format!("WinSta0\\{}", self.desktop));
        let startup = STARTUPINFOEXW {
            StartupInfo: STARTUPINFOW {
                cb: size_of_u32::<STARTUPINFOEXW>(),
                lpDesktop: desktop.as_mut_ptr(),
                ..Default::default()
            },
            lpAttributeList: lineage.as_mut().map_or(ptr::null_mut(), Lineage::list),
        };
        let mut created = PROCESS_INFORMATION::default();
        let success = unsafe {
            CreateProcessW(
                application.as_ptr(),
                command_line.as_mut_ptr(),
                ptr::null(),
                ptr::null(),
                0,
                CREATE_SUSPENDED | EXTENDED_STARTUPINFO_PRESENT,
                ptr::null(),
                directory.as_ptr(),
                (&raw const startup).cast(),
                &raw mut created,
            )
        };
        if success == 0 {
            return Err(HostError::last("lancement de Spotify"));
        }
        Ok(Launched {
            process: unsafe { OwnedHandle::from_raw_handle(created.hProcess) },
            main_thread: unsafe { OwnedHandle::from_raw_handle(created.hThread) },
        })
    }
}

impl Launched {
    pub fn join(&self, job: &OwnedHandle) -> Result<(), HostError> {
        let process = self.process.as_raw_handle();
        if unsafe { AssignProcessToJobObject(job.as_raw_handle(), process) } == 0 {
            let error = HostError::last("rattachement de Spotify");
            unsafe { TerminateProcess(process, 1) };
            return Err(error);
        }
        self.resume();
        Ok(())
    }

    pub fn succeeds(&self) -> bool {
        self.resume();
        let process = self.process.as_raw_handle();
        let mut code = 1;
        unsafe {
            WaitForSingleObject(process, INFINITE) == WAIT_OBJECT_0
                && GetExitCodeProcess(process, &raw mut code) != 0
                && code == 0
        }
    }

    fn resume(&self) {
        unsafe { ResumeThread(self.main_thread.as_raw_handle()) };
    }
}

struct Lineage(Vec<usize>);

impl Lineage {
    fn from(parent: &HANDLE) -> Result<Self, HostError> {
        let refused = || HostError::last("préparation du lancement");
        let mut size = 0;
        unsafe { InitializeProcThreadAttributeList(ptr::null_mut(), 1, 0, &raw mut size) };
        let mut memory = vec![0_usize; size.div_ceil(size_of::<usize>())];
        let list = memory.as_mut_ptr().cast::<c_void>();
        if unsafe { InitializeProcThreadAttributeList(list, 1, 0, &raw mut size) } == 0 {
            return Err(refused());
        }
        let lineage = Self(memory);
        let success = unsafe {
            UpdateProcThreadAttribute(
                list,
                0,
                PROC_THREAD_ATTRIBUTE_PARENT_PROCESS as usize,
                ptr::from_ref(parent).cast(),
                size_of::<HANDLE>(),
                ptr::null_mut(),
                ptr::null(),
            )
        };
        if success == 0 {
            return Err(refused());
        }
        Ok(lineage)
    }

    fn list(&mut self) -> LPPROC_THREAD_ATTRIBUTE_LIST {
        self.0.as_mut_ptr().cast()
    }
}

impl Drop for Lineage {
    fn drop(&mut self) {
        unsafe { DeleteProcThreadAttributeList(self.list()) };
    }
}

pub fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain(iter::once(0)).collect()
}

pub const fn size_of_u32<T>() -> u32 {
    #[allow(clippy::cast_possible_truncation)]
    let size = size_of::<T>() as u32;
    size
}
