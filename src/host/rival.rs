mod activator;

use std::fs;
use std::os::windows::io::{AsRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::ptr;
use std::thread;
use std::time::Duration;

use windows::Management::Deployment::PackageManager;
use windows::core::{HSTRING, PCWSTR, w};
use windows_sys::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS};
use windows_sys::Win32::Storage::Packaging::Appx::GetPackagesByPackageFamily;
use windows_sys::Win32::System::Threading::TerminateProcess;

use super::{HostError, windows as platform};

const FAMILY: PCWSTR = w!("SpotifyAB.SpotifyMusic_zpdnekdrzrea0");
const HOME: &str = r"Packages\SpotifyAB.SpotifyMusic_zpdnekdrzrea0";
const CACHES: &str = "LocalCache";
const SETTINGS: &str = "LocalState";
const DIVERTED: &str = r"LocalCache\Local";
const DOORMAN: &str = "--doorman";
const SHIFT: Duration = Duration::from_mins(1);

pub struct Pass(OwnedHandle);

impl Pass {
    pub fn process(&self) -> &OwnedHandle {
        &self.0
    }
}

impl Drop for Pass {
    fn drop(&mut self) {
        unsafe { TerminateProcess(self.0.as_raw_handle(), 0) };
    }
}

pub fn is_installed() -> bool {
    !packages().is_empty()
}

pub fn pass() -> Result<Option<Pass>, HostError> {
    if !is_installed() {
        return Ok(None);
    }
    let doorman = PathBuf::from(std::env::var_os("DOORMAN").unwrap_or_default());
    activator::admit(&doorman, DOORMAN)
        .map(|process| Some(Pass(process)))
        .map_err(|error| HostError::Download(format!("{error:?}")))
}

pub fn keeps_door() -> bool {
    let called = std::env::args().any(|argument| argument == DOORMAN);
    if called {
        thread::sleep(SHIFT);
    }
    called
}

pub fn caches() -> Option<PathBuf> {
    home().map(|home| home.join(CACHES))
}

pub fn settings() -> Option<PathBuf> {
    home().map(|home| home.join(SETTINGS))
}

pub fn bring_back(folder: &Path) {
    let diverted = platform::data_directory()
        .and_then(|data| folder.strip_prefix(data).ok().map(Path::to_owned))
        .and_then(|place| Some(home()?.join(DIVERTED).join(place)));
    if let Some(diverted) = diverted.filter(|diverted| diverted.is_dir())
        && fs::remove_dir(folder).is_ok()
    {
        let _ = fs::rename(diverted, folder);
    }
}

pub fn remove() -> Result<(), HostError> {
    let manager = PackageManager::new().map_err(refused)?;
    for package in packages() {
        manager
            .RemovePackageAsync(&package)
            .and_then(|removal| removal.join())
            .map_err(refused)?;
    }
    if is_installed() {
        Err(HostError::Rival)
    } else {
        Ok(())
    }
}

fn home() -> Option<PathBuf> {
    let data = platform::data_directory()?;
    is_installed().then(|| data.join(HOME))
}

fn packages() -> Vec<HSTRING> {
    let (mut count, mut length) = (0, 0);
    let outcome = unsafe {
        GetPackagesByPackageFamily(
            FAMILY.0,
            &raw mut count,
            ptr::null_mut(),
            &raw mut length,
            ptr::null_mut(),
        )
    };
    if outcome != ERROR_INSUFFICIENT_BUFFER {
        return Vec::new();
    }
    let mut names = vec![ptr::null_mut(); count as usize];
    let mut text = vec![0_u16; length as usize];
    let outcome = unsafe {
        GetPackagesByPackageFamily(
            FAMILY.0,
            &raw mut count,
            names.as_mut_ptr(),
            &raw mut length,
            text.as_mut_ptr(),
        )
    };
    if outcome != ERROR_SUCCESS {
        return Vec::new();
    }
    text.split(|&unit| unit == 0)
        .filter(|name| !name.is_empty())
        .map(HSTRING::from_wide)
        .collect()
}

fn refused(_: windows::core::Error) -> HostError {
    HostError::Rival
}
